export type AgentScriptType = "task" | "workflow" | "template" | "utility";
export type AgentScriptRisk = "read" | "write" | "render";
export type AgentScriptLanguage = "node" | "python" | "powershell" | "binary" | "bun";
export type AgentScriptRunStatus = "queued" | "running" | "completed" | "failed" | "cancelled";
export type AgentScriptStepStatus = "queued" | "running" | "completed" | "failed" | "skipped";

export type AgentScriptInput = {
  id: string;
  label: string;
  description?: string;
  type: "text" | "textarea" | "path" | "number" | "choice";
  required?: boolean;
  hidden?: boolean;
  placeholder?: string;
  minimum?: number;
  maximum?: number;
  step?: number;
  integer?: boolean;
  choices?: string[];
};

export type AgentScriptWorkflowStepDefinition = {
  scriptId: string;
  label: string;
  inputs?: Record<string, string | { input: string }>;
};

export type AgentScriptDocumentedStepDefinition = {
  title: string;
  tool: string;
  deliverable: string;
};

export type AgentScriptStepDefinition = string | AgentScriptWorkflowStepDefinition | AgentScriptDocumentedStepDefinition;

export type AgentScriptResources = {
  profile: string;
  memoryMiB: number;
  cpuThreads: number;
  locks: string[];
};

export type AgentScriptDefinition = {
  id: string;
  name: string;
  type: AgentScriptType;
  family: string;
  description: string;
  agentRole: string;
  language: AgentScriptLanguage;
  risk: AgentScriptRisk;
  resources: AgentScriptResources;
  entrypoint?: string;
  commandPreview: string;
  inputs: AgentScriptInput[];
  steps: AgentScriptStepDefinition[];
  outputs: string[];
  estimatedDurationSeconds: number;
  reversible: boolean;
  desktopApprovalOnly?: boolean;
  conversationApprovalAllowed?: boolean;
  executionDisabledReason?: string;
  registerProjectArtifacts?: boolean;
  reviewApprovalRequired?: string;
  timeoutSeconds?: number;
  gracefulCancellation?: boolean;
  automaticMaintenance?: boolean;
};

export type AgentScriptLogLine = {
  timestamp: string;
  stream: "system" | "stdout" | "stderr";
  message: string;
};

export type AgentScriptStepRun = {
  stepId: string;
  label: string;
  status: AgentScriptStepStatus;
  startedAt?: string;
  completedAt?: string;
  exitCode?: number | null;
  error?: string;
};

export type AgentScriptHumanApproval = {
  approvalId?: string;
  approvedBy?: string;
  scriptId?: string;
  projectId?: string;
  approvedAt?: string;
  inputsFingerprint?: string;
};

export type AgentScriptRun = {
  runId: string;
  processId?: number;
  projectId: string;
  scriptId: string;
  scriptType: AgentScriptType;
  status: AgentScriptRunStatus;
  dryRun: boolean;
  resources: AgentScriptResources;
  inputs: Record<string, string>;
  commandPreview: string[];
  steps: AgentScriptStepRun[];
  logs: AgentScriptLogLine[];
  logsTruncated?: boolean;
  droppedLogLines?: number;
  droppedLogCharacters?: number;
  createdAt: string;
  startedAt?: string;
  completedAt?: string;
  updatedAt?: string;
  error?: string;
  humanApproval?: AgentScriptHumanApproval | null;
};

export type AgentScriptCatalogResponse = {
  scripts: AgentScriptDefinition[];
  runs: AgentScriptRun[];
  activeRunId?: string;
  activeRunIds?: string[];
};

const SCRIPT_TYPES: readonly AgentScriptType[] = ["task", "workflow", "template", "utility"];
const SCRIPT_RISKS: readonly AgentScriptRisk[] = ["read", "write", "render"];
const SCRIPT_LANGUAGES: readonly AgentScriptLanguage[] = ["node", "python", "powershell", "binary", "bun"];
const SCRIPT_RUN_STATUSES: readonly AgentScriptRunStatus[] = ["queued", "running", "completed", "failed", "cancelled"];
const SCRIPT_STEP_STATUSES: readonly AgentScriptStepStatus[] = ["queued", "running", "completed", "failed", "skipped"];
const SCRIPT_INPUT_TYPES: readonly AgentScriptInput["type"][] = ["text", "textarea", "path", "number", "choice"];

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function invalidAgentScriptResponse(path: string): never {
  throw new Error(`Le registre des scripts a renvoyé un format invalide (${path}).`);
}

function requiredScriptString(value: unknown, path: string, allowEmpty = false): string {
  if (typeof value !== "string" || (!allowEmpty && !value.trim())) return invalidAgentScriptResponse(path);
  return value;
}

function validScriptTimestamp(value: unknown, path: string): string {
  const timestamp = requiredScriptString(value, path);
  if (!Number.isFinite(Date.parse(timestamp))) return invalidAgentScriptResponse(path);
  return timestamp;
}

function requiredScriptNumber(value: unknown, path: string): number {
  if (typeof value !== "number" || !Number.isFinite(value)) return invalidAgentScriptResponse(path);
  return value;
}

function validateScriptStringArray(value: unknown, path: string): void {
  if (!Array.isArray(value) || !value.every((item) => typeof item === "string")) invalidAgentScriptResponse(path);
}

function validateAgentScriptResources(value: unknown, path: string): void {
  const resources = isRecord(value) ? value : invalidAgentScriptResponse(path);
  requiredScriptString(resources.profile, `${path}.profile`);
  requiredScriptNumber(resources.memoryMiB, `${path}.memoryMiB`);
  requiredScriptNumber(resources.cpuThreads, `${path}.cpuThreads`);
  validateScriptStringArray(resources.locks, `${path}.locks`);
}

function validateScriptInput(value: unknown, path: string): void {
  const input = isRecord(value) ? value : invalidAgentScriptResponse(path);
  requiredScriptString(input.id, `${path}.id`);
  requiredScriptString(input.label, `${path}.label`);
  if (!SCRIPT_INPUT_TYPES.includes(input.type as AgentScriptInput["type"])) invalidAgentScriptResponse(`${path}.type`);
  for (const key of ["description", "placeholder"] as const) {
    if (input[key] !== undefined && typeof input[key] !== "string") invalidAgentScriptResponse(`${path}.${key}`);
  }
  for (const key of ["required", "hidden", "integer"] as const) {
    if (input[key] !== undefined && typeof input[key] !== "boolean") invalidAgentScriptResponse(`${path}.${key}`);
  }
  for (const key of ["minimum", "maximum", "step"] as const) {
    if (input[key] !== undefined) requiredScriptNumber(input[key], `${path}.${key}`);
  }
  if (input.choices !== undefined) validateScriptStringArray(input.choices, `${path}.choices`);
}

function validateAgentScriptDefinition(value: unknown, path: string): AgentScriptDefinition {
  const script = isRecord(value) ? value : invalidAgentScriptResponse(path);
  requiredScriptString(script.id, `${path}.id`);
  requiredScriptString(script.name, `${path}.name`);
  if (!SCRIPT_TYPES.includes(script.type as AgentScriptType)) invalidAgentScriptResponse(`${path}.type`);
  requiredScriptString(script.family, `${path}.family`);
  requiredScriptString(script.description, `${path}.description`);
  requiredScriptString(script.agentRole, `${path}.agentRole`);
  if (!SCRIPT_LANGUAGES.includes(script.language as AgentScriptLanguage)) invalidAgentScriptResponse(`${path}.language`);
  if (!SCRIPT_RISKS.includes(script.risk as AgentScriptRisk)) invalidAgentScriptResponse(`${path}.risk`);
  validateAgentScriptResources(script.resources, `${path}.resources`);
  if (script.entrypoint !== undefined) requiredScriptString(script.entrypoint, `${path}.entrypoint`);
  requiredScriptString(script.commandPreview, `${path}.commandPreview`);
  if (!Array.isArray(script.inputs)) invalidAgentScriptResponse(`${path}.inputs`);
  script.inputs.forEach((input, index) => validateScriptInput(input, `${path}.inputs[${index}]`));
  if (!Array.isArray(script.steps)) invalidAgentScriptResponse(`${path}.steps`);
  script.steps.forEach((step, index) => validateAgentScriptStepDefinition(step, `${path}.steps[${index}]`));
  validateScriptStringArray(script.outputs, `${path}.outputs`);
  requiredScriptNumber(script.estimatedDurationSeconds, `${path}.estimatedDurationSeconds`);
  if (typeof script.reversible !== "boolean") invalidAgentScriptResponse(`${path}.reversible`);
  for (const key of ["desktopApprovalOnly", "conversationApprovalAllowed", "registerProjectArtifacts", "gracefulCancellation", "automaticMaintenance"] as const) {
    if (script[key] !== undefined && typeof script[key] !== "boolean") invalidAgentScriptResponse(`${path}.${key}`);
  }
  if (script.reviewApprovalRequired !== undefined) requiredScriptString(script.reviewApprovalRequired, `${path}.reviewApprovalRequired`);
  if (script.timeoutSeconds !== undefined) requiredScriptNumber(script.timeoutSeconds, `${path}.timeoutSeconds`);
  return script as unknown as AgentScriptDefinition;
}

function validateAgentScriptStepDefinition(value: unknown, path: string): void {
  if (typeof value === "string") {
    requiredScriptString(value, path);
    return;
  }
  const step = isRecord(value) ? value : invalidAgentScriptResponse(path);
  if (step.scriptId !== undefined || step.label !== undefined) {
    requiredScriptString(step.scriptId, `${path}.scriptId`);
    requiredScriptString(step.label, `${path}.label`);
    if (step.inputs !== undefined) {
      if (!isRecord(step.inputs)) invalidAgentScriptResponse(`${path}.inputs`);
      for (const [key, input] of Object.entries(step.inputs)) {
        if (typeof input === "string") continue;
        if (!isRecord(input) || typeof input.input !== "string") invalidAgentScriptResponse(`${path}.inputs.${key}`);
      }
    }
    return;
  }
  requiredScriptString(step.title, `${path}.title`);
  requiredScriptString(step.tool, `${path}.tool`);
  requiredScriptString(step.deliverable, `${path}.deliverable`);
}

function validateAgentScriptRun(value: unknown, path: string): AgentScriptRun {
  const run = isRecord(value) ? value : invalidAgentScriptResponse(path);
  requiredScriptString(run.runId, `${path}.runId`);
  if (run.processId !== undefined && (!Number.isInteger(run.processId) || (run.processId as number) < 1)) invalidAgentScriptResponse(`${path}.processId`);
  requiredScriptString(run.projectId, `${path}.projectId`);
  requiredScriptString(run.scriptId, `${path}.scriptId`);
  if (!SCRIPT_TYPES.includes(run.scriptType as AgentScriptType)) invalidAgentScriptResponse(`${path}.scriptType`);
  if (!SCRIPT_RUN_STATUSES.includes(run.status as AgentScriptRunStatus)) invalidAgentScriptResponse(`${path}.status`);
  if (typeof run.dryRun !== "boolean") invalidAgentScriptResponse(`${path}.dryRun`);
  validateAgentScriptResources(run.resources, `${path}.resources`);
  if (!isRecord(run.inputs) || !Object.values(run.inputs).every((input) => typeof input === "string")) invalidAgentScriptResponse(`${path}.inputs`);
  validateScriptStringArray(run.commandPreview, `${path}.commandPreview`);
  if (!Array.isArray(run.steps)) invalidAgentScriptResponse(`${path}.steps`);
  run.steps.forEach((value, index) => {
    const step = isRecord(value) ? value : invalidAgentScriptResponse(`${path}.steps[${index}]`);
    requiredScriptString(step.stepId, `${path}.steps[${index}].stepId`);
    requiredScriptString(step.label, `${path}.steps[${index}].label`);
    if (!SCRIPT_STEP_STATUSES.includes(step.status as AgentScriptStepStatus)) invalidAgentScriptResponse(`${path}.steps[${index}].status`);
    for (const key of ["startedAt", "completedAt"] as const) {
      if (step[key] !== undefined) validScriptTimestamp(step[key], `${path}.steps[${index}].${key}`);
    }
    if (step.exitCode !== undefined && step.exitCode !== null && (!Number.isInteger(step.exitCode))) invalidAgentScriptResponse(`${path}.steps[${index}].exitCode`);
    if (step.error !== undefined && typeof step.error !== "string") invalidAgentScriptResponse(`${path}.steps[${index}].error`);
  });
  if (!Array.isArray(run.logs)) invalidAgentScriptResponse(`${path}.logs`);
  run.logs.forEach((value, index) => {
    const log = isRecord(value) ? value : invalidAgentScriptResponse(`${path}.logs[${index}]`);
    validScriptTimestamp(log.timestamp, `${path}.logs[${index}].timestamp`);
    if (!["system", "stdout", "stderr"].includes(log.stream as string)) invalidAgentScriptResponse(`${path}.logs[${index}].stream`);
    requiredScriptString(log.message, `${path}.logs[${index}].message`, true);
  });
  if (run.logsTruncated !== undefined && typeof run.logsTruncated !== "boolean") invalidAgentScriptResponse(`${path}.logsTruncated`);
  for (const key of ["droppedLogLines", "droppedLogCharacters"] as const) {
    const count = run[key];
    if (count !== undefined && (typeof count !== "number" || !Number.isSafeInteger(count) || count < 0)) {
      invalidAgentScriptResponse(`${path}.${key}`);
    }
  }
  validScriptTimestamp(run.createdAt, `${path}.createdAt`);
  for (const key of ["startedAt", "completedAt", "updatedAt"] as const) {
    if (run[key] !== undefined) validScriptTimestamp(run[key], `${path}.${key}`);
  }
  if (run.error !== undefined && typeof run.error !== "string") invalidAgentScriptResponse(`${path}.error`);
  if (run.humanApproval !== undefined && run.humanApproval !== null) {
    const approval = isRecord(run.humanApproval) ? run.humanApproval : invalidAgentScriptResponse(`${path}.humanApproval`);
    for (const key of ["approvalId", "approvedBy", "scriptId", "projectId", "approvedAt", "inputsFingerprint"] as const) {
      if (approval[key] !== undefined && typeof approval[key] !== "string") invalidAgentScriptResponse(`${path}.humanApproval.${key}`);
    }
  }
  return run as unknown as AgentScriptRun;
}

export function parseAgentScriptCatalogResponse(payload: unknown): AgentScriptCatalogResponse {
  const response = isRecord(payload) ? payload : invalidAgentScriptResponse("response");
  if (!Array.isArray(response.scripts)) invalidAgentScriptResponse("scripts");
  if (!Array.isArray(response.runs)) invalidAgentScriptResponse("runs");
  const scripts = response.scripts.map((script, index) => validateAgentScriptDefinition(script, `scripts[${index}]`));
  const runs = response.runs.map((run, index) => validateAgentScriptRun(run, `runs[${index}]`));
  if (response.activeRunId !== undefined && typeof response.activeRunId !== "string") invalidAgentScriptResponse("activeRunId");
  if (response.activeRunIds !== undefined && (!Array.isArray(response.activeRunIds) || !response.activeRunIds.every((id) => typeof id === "string"))) invalidAgentScriptResponse("activeRunIds");
  return {
    scripts,
    runs,
    ...(response.activeRunId !== undefined ? { activeRunId: response.activeRunId } : {}),
    ...(response.activeRunIds !== undefined ? { activeRunIds: response.activeRunIds as string[] } : {}),
  };
}

export function parseAgentScriptRunResponse(payload: unknown): AgentScriptRun {
  const response = isRecord(payload) ? payload : invalidAgentScriptResponse("response");
  return validateAgentScriptRun(response.run, "run");
}
