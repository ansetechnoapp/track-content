export type ClientRequestStatus = 400 | 404 | 409 | 422;

/** Expected request or business-precondition failure that is safe to return to the caller. */
export class ClientRequestError extends Error {
  readonly status: ClientRequestStatus;

  constructor(message: string, status: ClientRequestStatus = 400) {
    super(message);
    this.name = "ClientRequestError";
    this.status = status;
  }
}

export function readableErrorMessage(error: unknown, fallback: string): string {
  if (error instanceof Error && error.message) return error.message;
  if (typeof error === "string" && error) return error;
  if (!error || typeof error !== "object") return fallback;

  const value = error as { data?: unknown; error?: unknown; message?: unknown };
  if (typeof value.data === "string" && value.data) return value.data;
  if (value.data && typeof value.data === "object") {
    const data = value.data as { error?: unknown; message?: unknown };
    if (typeof data.error === "string" && data.error) return data.error;
    if (typeof data.message === "string" && data.message) return data.message;
  }
  if (typeof value.error === "string" && value.error) return value.error;
  if (typeof value.message === "string" && value.message) return value.message;
  return fallback;
}
