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
