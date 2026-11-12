import { links } from "~/lib/links";

const API_URL = (import.meta.env.VITE_API_URL ?? "").replace(/\/$/, "");

export const useMocks = import.meta.env.VITE_USE_MOCKS === "true";

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

type Expect = "json" | "text" | "none";

interface RequestOptions {
  method?: "GET" | "POST" | "PUT" | "PATCH" | "DELETE";
  json?: unknown;
  expect?: Expect;
}

/**
 * Calls the Rust backend from the browser. The JWT lives in the httpOnly
 * `auth` cookie, which the browser sends by itself: same origin in production
 * (reverse proxy) and in dev (Vite proxy). With a cross-origin VITE_API_URL
 * the backend must allow CORS with credentials.
 *
 * A 401 sends the user to the Rust login page, as the Tera handlers did with
 * `Redirect::to(LOGIN)` / `HxRedirect::login()`.
 */
export async function request<T = unknown>(path: string, opts: RequestOptions = {}): Promise<T> {
  const headers: Record<string, string> = { accept: "application/json" };
  let body: string | undefined;
  if (opts.json !== undefined) {
    headers["content-type"] = "application/json";
    body = JSON.stringify(opts.json);
  }

  const res = await fetch(`${API_URL}${path}`, {
    method: opts.method ?? "GET",
    headers,
    body,
    credentials: "include",
  });

  if (res.status === 401) {
    window.location.assign(links.login());
    throw new ApiError(401, "Your session has expired. Please log in again.");
  }

  if (!res.ok) throw new ApiError(res.status, await readError(res));

  switch (opts.expect ?? "json") {
    case "json":
      return (await res.json()) as T;
    case "text":
      return (await res.text()) as T;
    case "none":
      return undefined as T;
  }
}

/** Loco errors are JSON `{ error, description }`; fall back to the raw text. */
async function readError(res: Response): Promise<string> {
  const text = await res.text();
  try {
    const parsed = JSON.parse(text);
    return parsed.description ?? parsed.message ?? parsed.error ?? text;
  } catch {
    return text || `${res.status} ${res.statusText}`;
  }
}

/**
 * Loads the in-browser mock backend on demand. The env check is written inline
 * so Vite folds it to a constant and drops the mock chunk when mocks are off.
 */
export const loadMock =
  import.meta.env.VITE_USE_MOCKS === "true"
    ? () => import("./mock").then((m) => m.mock)
    : () => Promise.reject(new Error("Mocks are disabled (VITE_USE_MOCKS)"));
