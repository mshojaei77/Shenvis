export type BackendStatus = {
  url: string;
  pid: number | null;
  ready: boolean;
};

export type BackendResponse<T = unknown> = {
  status: number;
  ok: boolean;
  payload: T;
};

declare global {
  interface Window {
    atlasstudio: {
      backend: {
        status: () => Promise<BackendStatus>;
        url: () => Promise<string>;
        request: <T = unknown>(request: {
          path: string;
          method?: string;
          body?: unknown;
        }) => Promise<BackendResponse<T>>;
      };
    };
  }
}

export {};
