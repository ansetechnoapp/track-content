import { getChatGPTUser, type ChatGPTUser } from "../chatgpt-auth";
import { UnauthorizedError } from "./request-errors";

export { isUnauthorized, UnauthorizedError } from "./request-errors";

export async function requireRequestUser(): Promise<ChatGPTUser> {
  const user = await getChatGPTUser();
  if (!user) throw new UnauthorizedError();
  return user;
}

