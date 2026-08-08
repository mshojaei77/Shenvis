import { spawn, spawnSync, type ChildProcessWithoutNullStreams } from "node:child_process";
import net from "node:net";
import path from "node:path";

export type BackendStatus = {
  url: string;
  pid: number | null;
  ready: boolean;
};

async function findFreePort(): Promise<number> {
  return await new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const address = server.address();
      if (!address || typeof address === "string") {
        server.close();
        reject(new Error("Could not determine a free local port"));
        return;
      }
      const { port } = address;
      server.close(() => resolve(port));
    });
  });
}

async function waitForHealth(url: string, timeoutMs = 20_000): Promise<void> {
  const startedAt = Date.now();
  let lastError = "backend did not respond";

  while (Date.now() - startedAt < timeoutMs) {
    try {
      const response = await fetch(`${url}/health`);
      if (response.ok) return;
      lastError = `health endpoint returned ${response.status}`;
    } catch (error) {
      lastError = error instanceof Error ? error.message : String(error);
    }
    await new Promise((resolve) => setTimeout(resolve, 250));
  }

  throw new Error(`Python service failed to become ready: ${lastError}`);
}

export class PythonSupervisor {
  private child: ChildProcessWithoutNullStreams | undefined;
  private baseUrl: string | undefined;

  async start(appPath: string, resourcesPath: string, isPackaged = false): Promise<BackendStatus> {
    if (this.child && this.baseUrl) {
      return { url: this.baseUrl, pid: this.child.pid ?? null, ready: true };
    }

    const port = await findFreePort();
    const packagedExecutable = path.join(resourcesPath, "python", "atlasstudio-service.exe");
    const configuredExecutable = process.env.ATLASSTUDIO_PYTHON_EXECUTABLE;
    const packaged = isPackaged || process.env.NODE_ENV === "production";

    const command = configuredExecutable ?? (packaged ? packagedExecutable : "uv");
    const args = configuredExecutable || packaged
      ? ["--host", "127.0.0.1", "--port", String(port)]
      : [
          "run",
          "--project",
          path.resolve(appPath, "../../services/python"),
          "python",
          "-m",
          "atlasstudio_service.main",
          "--host",
          "127.0.0.1",
          "--port",
          String(port),
        ];

    this.baseUrl = `http://127.0.0.1:${port}`;
    this.child = spawn(command, args, {
      cwd: packaged ? path.dirname(packagedExecutable) : appPath,
      env: {
        ...process.env,
        ATLASSTUDIO_API_HOST: "127.0.0.1",
        ATLASSTUDIO_API_PORT: String(port),
      },
      stdio: "pipe",
      windowsHide: true,
    });

    this.child.stdout.on("data", (chunk: Buffer) => {
      console.log(`[python] ${chunk.toString().trimEnd()}`);
    });
    this.child.stderr.on("data", (chunk: Buffer) => {
      console.error(`[python] ${chunk.toString().trimEnd()}`);
    });
    this.child.once("exit", (code, signal) => {
      console.log(`[python] exited with code=${code ?? "null"} signal=${signal ?? "null"}`);
      this.child = undefined;
    });

    await waitForHealth(this.baseUrl);
    return { url: this.baseUrl, pid: this.child.pid ?? null, ready: true };
  }

  getStatus(): BackendStatus {
    return {
      url: this.baseUrl ?? "",
      pid: this.child?.pid ?? null,
      ready: Boolean(this.child && this.baseUrl),
    };
  }

  async stop(): Promise<void> {
    const child = this.child;
    this.child = undefined;
    this.baseUrl = undefined;
    if (!child?.pid) return;

    if (process.platform === "win32") {
      spawnSync("taskkill", ["/pid", String(child.pid), "/t", "/f"], {
        windowsHide: true,
        stdio: "ignore",
      });
      return;
    }

    child.kill("SIGTERM");
  }
}
