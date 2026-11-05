export function isClientResponseClosed(request, response) {
  return Boolean(
    request?.aborted
    || response?.destroyed
    || response?.writableEnded
    || response?.writable === false,
  );
}
