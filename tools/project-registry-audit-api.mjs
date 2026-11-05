export const PROJECT_REGISTRY_API_TIMEOUT_MS = 12_000;
export const PROJECT_REGISTRY_API_MAX_ATTEMPTS = 2;

const RETRYABLE_NETWORK_CODES = new Set([
  "ECONNREFUSED",
  "ECONNRESET",
  "EHOSTUNREACH",
  "ENETUNREACH",
  "EPIPE",
  "ETIMEDOUT",
  "EAI_AGAIN",
]);

export class ProjectRegistryApiError extends Error {
  constructor(message, failureKind, retryable = false) {
    super(message);
    this.name = "ProjectRegistryApiError";
    this.failureKind = failureKind;
    this.retryable = retryable;
  }
}

function networkErrorCode(error) {
  return error?.cause?.code || error?.code || "";
}

function classifyFailure(error) {
  if (error instanceof ProjectRegistryApiError) {
    return { failureKind: error.failureKind, retryable: error.retryable };
  }
  if (error?.name === "TimeoutError" || error?.name === "AbortError" || networkErrorCode(error) === "ETIMEDOUT") {
    return { failureKind: "timeout", retryable: true };
  }
  if (RETRYABLE_NETWORK_CODES.has(networkErrorCode(error))) {
    return { failureKind: "network", retryable: true };
  }
  if (error instanceof SyntaxError) return { failureKind: "invalid-response", retryable: false };
  return { failureKind: "request", retryable: false };
}

export async function readProjectRegistryApi({
  url,
  validate,
  fetchImpl = globalThis.fetch,
  timeoutMs = PROJECT_REGISTRY_API_TIMEOUT_MS,
  maxAttempts = PROJECT_REGISTRY_API_MAX_ATTEMPTS,
  retryDelayMs = 250,
}) {
  const attemptsLimit = Math.max(1, Math.trunc(maxAttempts) || 1);
  for (let attempt = 1; attempt <= attemptsLimit; attempt += 1) {
    try {
      const response = await fetchImpl(url, {
        signal: AbortSignal.timeout(timeoutMs),
        cache: "no-store",
      });
      if (!response.ok) {
        throw new ProjectRegistryApiError(
          `HTTP ${response.status}`,
          response.status >= 500 ? "server-error" : "http-error",
          response.status >= 500,
        );
      }
      const body = await response.json();
      const value = validate(body);
      if (!value) {
        throw new ProjectRegistryApiError("réponse incompatible avec le contrat attendu", "invalid-response");
      }
      return { status: "available", value, attempts: attempt };
    } catch (error) {
      const failure = classifyFailure(error);
      if (failure.retryable && attempt < attemptsLimit) {
        if (retryDelayMs > 0) await new Promise((resolve) => setTimeout(resolve, retryDelayMs));
        continue;
      }
      return {
        status: "unavailable",
        value: null,
        reason: error instanceof Error ? error.message : String(error),
        failureKind: failure.failureKind,
        attempts: attempt,
      };
    }
  }
  return { status: "unavailable", value: null, reason: "requête interrompue", failureKind: "request", attempts: attemptsLimit };
}

export function validateCapcutInventoryResponse(body, capcutRoots, normalizePath) {
  if (body?.inventoryReady !== true || !Array.isArray(body.projects)) {
    throw new ProjectRegistryApiError("réponse incompatible avec le contrat attendu", "invalid-response");
  }
  const roots = capcutRoots.map(normalizePath).filter(Boolean);
  for (const project of body.projects) {
    const projectPath = normalizePath(project?.projectPath);
    if (!projectPath) {
      throw new ProjectRegistryApiError("un brouillon n’a pas de chemin valide", "invalid-response");
    }
    const insideManagedRoot = roots.some((root) => (
      projectPath === root || projectPath.startsWith(`${root}\\`)
    ));
    if (!insideManagedRoot) {
      throw new ProjectRegistryApiError(
        "au moins un brouillon se trouve hors des racines de brouillons gérées",
        "outside-managed-roots",
      );
    }
  }
  return body.projects;
}

export function capcutInventoryUnavailableNotice({ healthAvailable, failureKind }) {
  if (!healthAvailable) {
    return "Inventaire CapCut non interrogé: son service n’a pas confirmé son identité et ses capacités.";
  }
  if (failureKind === "outside-managed-roots") {
    return "Inventaire CapCut non vérifié: sa réponse ne correspond pas aux racines de brouillons gérées.";
  }
  return null;
}
