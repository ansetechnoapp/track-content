export const PROJECT_REGISTRY_AUDIT_STATUSES = Object.freeze([
  "in_sync",
  "divergent",
  "unverified",
]);

function requireObject(value, label) {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new Error(`${label} doit être un objet.`);
  }
  return value;
}

function nullableCount(value, label) {
  if (value === null) return null;
  if (!Number.isSafeInteger(value) || value < 0) throw new Error(`${label} doit être un compte nul, positif ou indisponible (null).`);
  return value;
}

function text(value, label, { nullable = false } = {}) {
  if (nullable && value === null) return null;
  if (typeof value !== "string") throw new Error(`${label} doit être du texte${nullable ? " ou null" : ""}.`);
  return value;
}

function stringList(value, label) {
  if (!Array.isArray(value) || value.some((item) => typeof item !== "string")) {
    throw new Error(`${label} doit être une liste de textes.`);
  }
  return value;
}

export function normalizeProjectRegistryAuditReport(input) {
  const source = requireObject(input, "Le rapport d’audit");
  if (source.schemaVersion !== 2 || !Number.isFinite(Date.parse(source.checkedAt))) {
    throw new Error("Le rapport source ne respecte pas le contrat d’audit v2.");
  }
  const canonical = requireObject(source.canonicalRegistry, "canonicalRegistry");
  const index = requireObject(source.index, "index");
  const dossiers = requireObject(source.desktopDossiers, "desktopDossiers");
  const sqlite = requireObject(source.desktopSqlite, "desktopSqlite");
  const studio = requireObject(source.studioD1, "studioD1");
  const capcut = requireObject(source.capcut, "capcut");
  const countFields = (value, label, withArchive) => ({
    total: nullableCount(value.total, `${label}.total`),
    ...(withArchive ? {
      active: nullableCount(value.active, `${label}.active`),
      archived: nullableCount(value.archived, `${label}.archived`),
    } : {}),
  });
  if (canonical.identitiesReady !== null && typeof canonical.identitiesReady !== "boolean") {
    throw new Error("canonicalRegistry.identitiesReady doit être un booléen ou null.");
  }
  if (canonical.status !== "available" && canonical.status !== "unavailable") {
    throw new Error("canonicalRegistry.status est invalide.");
  }
  if (typeof source.status !== "string" || !PROJECT_REGISTRY_AUDIT_STATUSES.includes(source.status)) {
    throw new Error("Le statut partagé du rapport est invalide.");
  }
  if (studio.status !== "available" && studio.status !== "unavailable") throw new Error("studioD1.status est invalide.");
  if (capcut.status !== "available" && capcut.status !== "unavailable") throw new Error("capcut.status est invalide.");
  const findings = stringList(source.findings, "findings");
  const unavailable = stringList(source.unavailable, "unavailable");
  const expectedStatus = resolveProjectRegistryAuditStatus({ findings, unavailable });
  if (source.status !== expectedStatus) {
    throw new Error("Le statut du rapport ne correspond pas à ses divergences et indisponibilités.");
  }
  if (canonical.status === "unavailable" && canonical.total !== null) throw new Error("Un registre canonique indisponible ne peut pas annoncer un compte.");
  if (studio.status === "unavailable" && studio.total !== null) throw new Error("Une source Studio indisponible ne peut pas annoncer un compte.");
  if (capcut.status === "unavailable" && capcut.allDrafts !== null) throw new Error("Un inventaire CapCut indisponible ne peut pas annoncer un compte.");

  return {
    schemaVersion: 3,
    checkedAt: source.checkedAt,
    status: source.status,
    canonicalRegistry: {
      path: text(canonical.path, "canonicalRegistry.path"),
      status: canonical.status,
      ...countFields(canonical, "canonicalRegistry", true),
      identitiesReady: canonical.identitiesReady,
    },
    index: { folderCount: nullableCount(index.folderCount, "index.folderCount") },
    desktopDossiers: {
      path: text(dossiers.path, "desktopDossiers.path", { nullable: true }),
      ...countFields(dossiers, "desktopDossiers", true),
    },
    desktopSqlite: {
      path: text(sqlite.path, "desktopSqlite.path", { nullable: true }),
      ...countFields(sqlite, "desktopSqlite", true),
    },
    studioD1: {
      status: studio.status,
      ...countFields(studio, "studioD1", true),
    },
    capcut: {
      status: capcut.status,
      serviceVersion: text(capcut.serviceVersion, "capcut.serviceVersion", { nullable: true }),
      allDrafts: nullableCount(capcut.allDrafts, "capcut.allDrafts"),
      linkedRegisteredDrafts: nullableCount(capcut.linkedRegisteredDrafts, "capcut.linkedRegisteredDrafts"),
    },
    findings,
    unavailable,
  };
}

export function resolveProjectRegistryAuditStatus({ findings = [], unavailable = [] } = {}) {
  // Keep a proven mismatch visible even when another participant is offline;
  // `unavailable` carries the separate fact that this divergent audit is partial.
  if (findings.length) return "divergent";
  if (unavailable.length) return "unverified";
  return "in_sync";
}
