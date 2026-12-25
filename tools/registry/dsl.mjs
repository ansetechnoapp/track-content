import path from "node:path";
import { fileURLToPath } from "node:url";

export const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../../", import.meta.url)));

export const input = (id, label, type = "text", options = {}) => ({ id, label, type, ...options });
export const arg = (id, options = {}) => ({ input: id, ...options });

export const VALID_SCRIPT_TYPES = Object.freeze(["task", "workflow", "template", "utility"]);
