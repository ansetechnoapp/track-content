type RuntimeEnv = { DB?: D1Database };

let cachedWarningLogged = false;

export function isMemoryD1FallbackAllowed(): boolean {
  return (
    typeof process !== "undefined" &&
    process.env.NODE_ENV !== "production" &&
    process.env.ALLOW_MEMORY_D1_FALLBACK === "1"
  );
}

async function readWorkerD1Binding(): Promise<D1Database | undefined> {
  try {
    const mod = await import("cloudflare:workers");
    return (mod.env as unknown as RuntimeEnv | undefined)?.DB;
  } catch {
    return undefined;
  }
}

export async function resolveOptionalD1Database(): Promise<D1Database | undefined> {
  const db = await readWorkerD1Binding();
  if (db) return db;

  if (isMemoryD1FallbackAllowed()) {
    if (!cachedWarningLogged) {
      cachedWarningLogged = true;
      console.error(
        "\x1b[31m[D1] MODE MÉMOIRE (non persistant) actif — binding D1 absent, repli autorisé par ALLOW_MEMORY_D1_FALLBACK=1.\x1b[0m",
      );
    }
    return undefined;
  }

  throw new Error(
    "D1 binding missing. Run via wrangler/local D1 or set ALLOW_MEMORY_D1_FALLBACK=1 in dev.",
  );
}

export async function isMemoryD1FallbackActive(): Promise<boolean> {
  const db = await readWorkerD1Binding();
  if (db) return false;
  return isMemoryD1FallbackAllowed();
}
