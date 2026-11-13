export const DESKTOP_SESSION_PROTOCOL_VERSION = 1;

export function isLocalDesktopHost(value) {
  const port = Number.parseInt(process.env.TRACK_APP_PORT || "3100", 10);
  return Number.isInteger(port)
    && typeof value === "string"
    && new RegExp(`^(?:localhost|127\\.0\\.0\\.1):${port}$`, "iu").test(value);
}

export function isCompatibleDesktopSession(value) {
  return Boolean(
    value
      && typeof value === "object"
      && value.schema_version === 1
      && value.service_id === "track-content-web-dev"
      && value.protocol_version === DESKTOP_SESSION_PROTOCOL_VERSION
      && value.environment === "development"
      && value.tools_path === "/tools"
      && (!process.env.TRACK_WORKTREE_ID || value.worktree_id === process.env.TRACK_WORKTREE_ID)
      && typeof value.instance_id === "string"
      && /^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/iu.test(value.instance_id)
      && typeof value.owner_key === "string"
      && value.owner_key.length > 0
      && value.persistence?.kind === "cloudflare-d1"
      && value.persistence?.ready === true
      && value.persistence?.mode === "local-development",
  );
}

export function desktopSessionWorktreeMismatch(value, expectedWorktreeId = process.env.TRACK_WORKTREE_ID) {
  return Boolean(
    typeof expectedWorktreeId === "string"
      && expectedWorktreeId.length > 0
      && value
      && typeof value === "object"
      && value.worktree_id !== expectedWorktreeId,
  );
}
