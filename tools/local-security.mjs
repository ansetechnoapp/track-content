const appPort = process.env.TRACK_APP_PORT || "3100";
const DEFAULT_ORIGINS = [
  `http://localhost:${appPort}`,
  `http://127.0.0.1:${appPort}`,
  `http://[::1]:${appPort}`,
];

/**
 * Local Node/Rust callers omit Origin. This gate preserves those clients and
 * rejects explicit browser origins outside the allowlist; it is not process
 * authentication and must not be used as proof of user identity.
 */

function configuredOrigins() {
  const configured = String(process.env.TRACK_ALLOWED_ORIGINS || "")
    .split(",")
    .map((origin) => origin.trim())
    .filter(Boolean);
  return new Set(configured.length ? configured : DEFAULT_ORIGINS);
}

export function allowedOrigin(headers) {
  const origin = typeof headers?.get === "function"
    ? headers.get("origin")
    : headers?.origin;
  if (!origin) return null;
  return configuredOrigins().has(origin) ? origin : undefined;
}

export function isAllowedOrigin(headers) {
  return allowedOrigin(headers) !== undefined;
}

export function applyLocalCors(response, headers, methods, exposedHeaders = "") {
  const origin = allowedOrigin(headers);
  if (origin) {
    response.headers.set("Access-Control-Allow-Origin", origin);
    response.headers.set("Vary", "Origin");
  }
  response.headers.set("Access-Control-Allow-Methods", methods);
  response.headers.set("Access-Control-Allow-Headers", "Content-Type");
  if (exposedHeaders) response.headers.set("Access-Control-Expose-Headers", exposedHeaders);
  return response;
}

export function localCorsHeaders(headers, methods) {
  const origin = allowedOrigin(headers);
  const result = {
    "Access-Control-Allow-Methods": methods,
    "Access-Control-Allow-Headers": "Content-Type",
  };
  if (origin) {
    result["Access-Control-Allow-Origin"] = origin;
    result.Vary = "Origin";
  }
  return result;
}
