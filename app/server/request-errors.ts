export class UnauthorizedError extends Error {
  constructor() {
    super("Authentification requise pour accéder à cet espace.");
    this.name = "UnauthorizedError";
  }
}

export class ForbiddenError extends Error {
  constructor() {
    super("Accès refusé : utilisateur non autorisé.");
    this.name = "ForbiddenError";
  }
}

export function isUnauthorized(error: unknown): boolean {
  return error instanceof UnauthorizedError;
}

export function isForbidden(error: unknown): boolean {
  return error instanceof ForbiddenError;
}
