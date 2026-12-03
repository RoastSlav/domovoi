/** The only way the UI talks to the hub: a typed client over the generated API contract. */
import createClient, { type Middleware } from "openapi-fetch";
import type { components, paths } from "./schema";

/** Response and request shapes from the API contract. */
export type Schemas = components["schemas"];

let csrfToken: string | null = null;

/** Remembers the session's CSRF token; every unsafe request sends it. */
export function setCsrfToken(token: string | null) {
  csrfToken = token;
}

const UNSAFE = new Set(["POST", "PUT", "PATCH", "DELETE"]);

const csrf: Middleware = {
  onRequest({ request }) {
    if (csrfToken && UNSAFE.has(request.method)) {
      request.headers.set("X-CSRF-Token", csrfToken);
    }
    return request;
  },
};

/** The typed API client. Paths and bodies are checked against `api/openapi.json`. */
export const api = createClient<paths>({ baseUrl: "", credentials: "same-origin" });
api.use(csrf);

/** An error from the hub, as its error body describes it. */
export class ApiError extends Error {
  constructor(
    /** HTTP status. */
    readonly status: number,
    /** The hub's error code, such as `not_found` or `wrong_password`. */
    readonly code: string,
    message: string,
    /** For `invalid`: each problem with the path of the field it is about. */
    readonly issues: ReadonlyArray<{ path: string; message: string; severity?: string }> = [],
  ) {
    super(message);
  }
}

/** Unwraps an openapi-fetch result: returns the data or throws an `ApiError`. */
export async function unwrap<T>(
  call: Promise<{ data?: T; error?: unknown; response: Response }>,
): Promise<T> {
  const { data, error, response } = await call;
  if (response.ok) {
    return data as T;
  }
  const body = (error ?? {}) as {
    error?: string;
    message?: string;
    issues?: Array<{ path: string; message: string; severity?: string }>;
  };
  throw new ApiError(
    response.status,
    body.error ?? "unknown",
    body.message ?? response.statusText,
    body.issues ?? [],
  );
}
