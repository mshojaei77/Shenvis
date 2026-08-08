import type { BackendResponse, BackendStatus } from "@/types/global";

const fallbackUrl = "http://127.0.0.1:8765";

export async function backendStatus(): Promise<BackendStatus> {
  if (window.atlasstudio?.backend) return window.atlasstudio.backend.status();
  return { url: fallbackUrl, pid: null, ready: false };
}

export async function backendRequest<T = unknown>(request: {
  path: string;
  method?: string;
  body?: unknown;
}): Promise<BackendResponse<T>> {
  if (window.atlasstudio?.backend) {
    return window.atlasstudio.backend.request<T>(request);
  }

  const response = await fetch(`${fallbackUrl}${request.path}`, {
    method: request.method ?? "GET",
    headers: request.body ? { "content-type": "application/json" } : undefined,
    body: request.body ? JSON.stringify(request.body) : undefined,
  });
  return {
    status: response.status,
    ok: response.ok,
    payload: (await response.json()) as T,
  };
}

export function websocketUrl(baseUrl: string, path: string): string {
  const url = new URL(baseUrl || fallbackUrl);
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
  url.pathname = path;
  return url.toString();
}
