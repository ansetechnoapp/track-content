type FailureRecord = Record<string, unknown>;

function isRecord(value: unknown): value is FailureRecord {
  return Boolean(value) && typeof value === "object";
}

/**
 * RTK thunk `unwrap()` may reject with a SerializedError object instead of a
 * native Error. Preserve that message when it crosses the client boundary.
 */
export function failureMessage(cause: unknown, fallback: string): string {
  const visited = new Set<unknown>();
  const read = (value: unknown, depth: number): string => {
    if (depth > 3 || value === null || value === undefined || visited.has(value)) return "";
    if (typeof value === "string") return value.trim();
    if (value instanceof Error) return value.message.trim();
    if (!isRecord(value)) return "";
    visited.add(value);
    for (const key of ["message", "error", "reason", "detail", "data", "payload"]) {
      const message = read(value[key], depth + 1);
      if (message) return message;
    }
    return "";
  };
  return read(cause, 0) || fallback;
}
