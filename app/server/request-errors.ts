export class UnauthorizedError extends Error {
  constructor() {
    super("Authentification requise pour accéder à cet espace.");
    this.name = "UnauthorizedError";
  }
}

export function isUnauthorized(error: unknown): boolean {
  return error instanceof UnauthorizedError;
}
