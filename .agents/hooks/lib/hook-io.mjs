/**
 * Entrée et sortie communes des hooks PreToolUse de Track Content.
 *
 * Deux clients appliquent les mêmes règles avec des formats différents :
 *  - Antigravity (`.agents/hooks.json`) : { toolCall: { name, args: { CommandLine | Path } } }
 *  - Claude Code (`.claude/settings.json`) : { tool_name, tool_input: { command | file_path } }
 *
 * Entrée illisible ou outil non surveillé : `readToolCall` renvoie `null` et le hook laisse passer.
 */
import fs from "node:fs";

const ANTIGRAVITY_TOOLS = {
  run_command: { kind: "command", field: "CommandLine", shell: "powershell" },
  write_file: { kind: "write", field: "Path" },
};

const CLAUDE_TOOLS = {
  Bash: { kind: "command", field: "command", shell: "bash" },
  PowerShell: { kind: "command", field: "command", shell: "powershell" },
  Write: { kind: "write", field: "file_path" },
};

function toCall(client, tools, name, input) {
  const tool = Object.hasOwn(tools, name) ? tools[name] : null;
  const value = tool ? input?.[tool.field] : null;
  if (typeof value !== "string" || !value.trim()) return null;
  return { client, kind: tool.kind, shell: tool.shell, field: tool.field, value, input };
}

export function readToolCall() {
  try {
    const payload = JSON.parse(fs.readFileSync(0, "utf8"));
    if (payload.toolCall) {
      return toCall("antigravity", ANTIGRAVITY_TOOLS, payload.toolCall.name, payload.toolCall.args);
    }
    return toCall("claude", CLAUDE_TOOLS, payload.tool_name, payload.tool_input);
  } catch {
    return null;
  }
}

/** Réponse neutre : le client garde son circuit d'autorisation normal. */
export const NO_DECISION = {};

export function denyResponse(call, reason) {
  if (call.client === "antigravity") return { decision: "deny", reason };
  return {
    hookSpecificOutput: {
      hookEventName: "PreToolUse",
      permissionDecision: "deny",
      permissionDecisionReason: reason,
    },
  };
}

/**
 * Remplace la commande. Côté Claude Code, aucune `permissionDecision` n'est renvoyée :
 * « allow » approuverait toute la ligne sans demander à l'utilisateur.
 */
export function rewriteResponse(call, command, reason) {
  if (call.client === "antigravity") {
    return { decision: "allow", reason, overwrite: { [call.field]: command } };
  }
  return {
    hookSpecificOutput: {
      hookEventName: "PreToolUse",
      updatedInput: { ...call.input, [call.field]: command },
    },
  };
}

export function respond(response) {
  process.stdout.write(JSON.stringify(response));
}
