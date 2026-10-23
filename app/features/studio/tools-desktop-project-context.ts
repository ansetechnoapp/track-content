export const TOOLS_DESKTOP_PROJECT_CONTEXT_EVENT = "track-content:desktop-project-context";

export type DesktopProjectContextProject = {
  project_id: string;
  title: string;
  draft_id: string;
};

export type DesktopProjectContextSnapshot = {
  schema_version: 1;
  session_id: string;
  request_id: string;
  revision: number;
  project: DesktopProjectContextProject | null;
};

export type DesktopProjectContextResult = "applied" | "rejected";

const UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value && typeof value === "object" && !Array.isArray(value));
}

export function parseDesktopProjectContext(value: unknown): DesktopProjectContextSnapshot | null {
  if (!isRecord(value)
    || value.schema_version !== 1
    || typeof value.session_id !== "string"
    || !UUID_PATTERN.test(value.session_id)
    || typeof value.request_id !== "string"
    || !UUID_PATTERN.test(value.request_id)
    || typeof value.revision !== "number"
    || !Number.isSafeInteger(value.revision)
    || value.revision < 0) return null;

  let project: DesktopProjectContextProject | null = null;
  if (value.project !== null) {
    if (!isRecord(value.project)
      || typeof value.project.project_id !== "string"
      || !value.project.project_id.trim()
      || typeof value.project.title !== "string"
      || !value.project.title
      || typeof value.project.draft_id !== "string") return null;
    project = {
      project_id: value.project.project_id,
      title: value.project.title,
      draft_id: value.project.draft_id,
    };
  }

  return {
    schema_version: 1,
    session_id: value.session_id,
    request_id: value.request_id,
    revision: value.revision,
    project,
  };
}

export function desktopProjectContextKey(snapshot: DesktopProjectContextSnapshot): string {
  return `${snapshot.session_id}:${snapshot.revision}:${snapshot.request_id}`;
}

export function desktopProjectContextResultMessage(
  snapshot: DesktopProjectContextSnapshot,
  status: DesktopProjectContextResult,
) {
  return {
    type: "desktop-project-context-result" as const,
    schema_version: snapshot.schema_version,
    session_id: snapshot.session_id,
    request_id: snapshot.request_id,
    revision: snapshot.revision,
    status,
    project_id: snapshot.project?.project_id || "",
  };
}

