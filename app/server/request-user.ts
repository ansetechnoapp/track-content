import { getChatGPTUser, isChatGPTUserAllowed, type ChatGPTUser } from "../chatgpt-auth";
import { ForbiddenError, UnauthorizedError } from "./request-errors";

export { ForbiddenError, isForbidden, isUnauthorized, UnauthorizedError } from "./request-errors";

export async function requireRequestUser(): Promise<ChatGPTUser> {
  const user = await getChatGPTUser();
  if (!user) throw new UnauthorizedError();
  if (!isChatGPTUserAllowed(user)) throw new ForbiddenError();
  return user;
}

