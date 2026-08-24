import { getChatGPTUser, type ChatGPTUser } from "../chatgpt-auth";

export class UnauthorizedError extends Error {
  constructor() {
    super("Authentification requise pour accéder à cet espace.");
    this.name = "UnauthorizedError";
  }
}

export async function requireRequestUser(): Promise<ChatGPTUser> {
  const user = await getChatGPTUser();
  if (!user) throw new UnauthorizedError();
  return user;
}

export function isUnauthorized(error: unknown): boolean {
  return error instanceof UnauthorizedError;
}

