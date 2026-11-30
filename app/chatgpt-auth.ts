import { headers } from "next/headers";
import { redirect } from "next/navigation";
import { ForbiddenError } from "./server/request-errors";

export type ChatGPTUser = {
  userId: string;
  displayName: string;
  email: string;
  fullName: string | null;
};

const USER_ID_HEADER = "oai-authenticated-user-id";
const USER_EMAIL_HEADER = "oai-authenticated-user-email";
const USER_FULL_NAME_HEADER = "oai-authenticated-user-full-name";
const USER_FULL_NAME_ENCODING_HEADER =
  "oai-authenticated-user-full-name-encoding";
const PERCENT_ENCODED_UTF8 = "percent-encoded-utf-8";
const SIGN_IN_PATH = "/signin-with-chatgpt";
const SIGN_OUT_PATH = "/signout-with-chatgpt";
const CALLBACK_PATH = "/callback";
const LOCAL_DEV_USER: ChatGPTUser = {
  userId: "local-dev-user",
  displayName: "Développement local",
  email: "local@localhost.invalid",
  fullName: "Développement local",
};

export async function getChatGPTUser(): Promise<ChatGPTUser | null> {
  const requestHeaders = await headers();
  const userId = requestHeaders.get(USER_ID_HEADER);
  const email = requestHeaders.get(USER_EMAIL_HEADER);
  if (!userId || !email) {
    return isLocalDevelopmentRequest(requestHeaders) ? LOCAL_DEV_USER : null;
  }

  const encodedFullName = requestHeaders.get(USER_FULL_NAME_HEADER);
  const fullName =
    encodedFullName &&
    requestHeaders.get(USER_FULL_NAME_ENCODING_HEADER) === PERCENT_ENCODED_UTF8
      ? safeDecodeURIComponent(encodedFullName)
      : null;

  return {
    userId,
    displayName: fullName ?? email,
    email,
    fullName,
  };
}

export function isLocalDevelopmentRequest(requestHeaders: Headers): boolean {
  const nodeEnv = typeof process === "undefined" ? undefined : process.env.NODE_ENV;
  const localAuthEnabled = typeof process === "undefined" ? undefined : process.env.ENABLE_LOCAL_DEV_AUTH;
  if (nodeEnv !== "development" || localAuthEnabled !== "1") return false;

  const forwardedFor = requestHeaders.get("x-forwarded-for")?.split(",")[0]?.trim().toLowerCase();
  if (forwardedFor && forwardedFor !== "127.0.0.1" && forwardedFor !== "::1" && forwardedFor !== "::ffff:127.0.0.1") {
    return false;
  }

  const host = requestHeaders.get("host")?.toLowerCase();
  return (
    host === "localhost" ||
    host?.startsWith("localhost:") === true ||
    host === "127.0.0.1" ||
    host?.startsWith("127.0.0.1:") === true ||
    host?.startsWith("[::1]") === true
  );
}

function parseAllowlist(raw: string | undefined, lowercase = false): Set<string> {
  if (!raw) return new Set();
  return new Set(
    raw
      .split(",")
      .map((item) => item.trim())
      .filter(Boolean)
      .map((item) => (lowercase ? item.toLowerCase() : item)),
  );
}

export function isChatGPTUserAllowed(user: ChatGPTUser): boolean {
  if (typeof process === "undefined") return true;
  const allowedEmails = parseAllowlist(process.env.ALLOWED_USER_EMAILS, true);
  const allowedIds = parseAllowlist(process.env.ALLOWED_USER_IDS, false);
  if (allowedEmails.size === 0 && allowedIds.size === 0) return true;
  return allowedEmails.has(user.email.toLowerCase()) || allowedIds.has(user.userId);
}

export async function requireChatGPTUser(
  returnTo: string,
): Promise<ChatGPTUser> {
  const user = await getChatGPTUser();
  if (!user) redirect(chatGPTSignInPath(returnTo));
  if (!isChatGPTUserAllowed(user)) throw new ForbiddenError();

  return user;
}

export function chatGPTSignInPath(returnTo: string): string {
  const safeReturnTo = safeRelativeReturnPath(returnTo);
  return `${SIGN_IN_PATH}?return_to=${encodeURIComponent(safeReturnTo)}`;
}

export function chatGPTSignOutPath(returnTo = "/"): string {
  const safeReturnTo = safeRelativeReturnPath(returnTo);
  return `${SIGN_OUT_PATH}?return_to=${encodeURIComponent(safeReturnTo)}`;
}

function safeRelativeReturnPath(value: string): string {
  if (!value.startsWith("/") || value.startsWith("//")) return "/";

  let url: URL;
  try {
    url = new URL(value, "https://app.local");
  } catch {
    return "/";
  }
  if (url.origin !== "https://app.local") return "/";
  if (isReservedAuthPath(url.pathname)) return "/";

  return `${url.pathname}${url.search}${url.hash}`;
}

function isReservedAuthPath(pathname: string): boolean {
  return (
    pathname === SIGN_IN_PATH ||
    pathname === SIGN_OUT_PATH ||
    pathname === CALLBACK_PATH
  );
}

function safeDecodeURIComponent(value: string): string | null {
  try {
    return decodeURIComponent(value);
  } catch {
    return null;
  }
}
