import path from "node:path";

function pathApi(platform) {
  return platform === "win32" ? path.win32 : path.posix;
}

function comparablePath(value, platform) {
  const api = pathApi(platform);
  const resolved = api.resolve(value);
  return platform === "win32" ? api.toNamespacedPath(resolved) : resolved;
}

export function relativePathOnDisk(root, candidate, { platform = process.platform } = {}) {
  const api = pathApi(platform);
  return api.relative(comparablePath(root, platform), comparablePath(candidate, platform));
}

export function samePathOnDisk(left, right, options = {}) {
  return relativePathOnDisk(left, right, options) === "";
}

export function isPathInside(root, candidate, { allowEqual = false, platform = process.platform } = {}) {
  const api = pathApi(platform);
  const relative = relativePathOnDisk(root, candidate, { platform });
  if (allowEqual && relative === "") return true;
  return relative !== ""
    && relative !== ".."
    && !relative.startsWith(`..${api.sep}`)
    && !api.isAbsolute(relative);
}
