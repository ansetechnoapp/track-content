export type AgentScriptType = "task" | "workflow" | "template" | "utility";
export type AgentScriptRisk = "read" | "write" | "render";
export type AgentScriptLanguage = "node" | "python" | "powershell" | "binary";
export type AgentScriptRunStatus = "queued" | "running" | "completed" | "failed" | "cancelled";
export type AgentScriptStepStatus = "queued" | "running" | "completed" | "failed" | "skipped";

export type AgentScriptInput = {
  id: string;
  label: string;
  description?: string;
  type: "text" | "path" | "number" | "choice";
  required?: boolean;
  placeholder?: string;
  minimum?: number;
  maximum?: number;
  integer?: boolean;
  choices?: string[];
};

export type AgentScriptStepDefinition = {
  scriptId: string;
  label: string;
  inputs?: Record<string, string | { input: string }>;
};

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
  entrypoint: string;
  commandPreview: string;
  inputs: AgentScriptInput[];
  steps: AgentScriptStepDefinition[];
  outputs: string[];
  estimatedDurationSeconds: number;
  reversible: boolean;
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

export type AgentScriptRun = {
  runId: string;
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
  createdAt: string;
  startedAt?: string;
  completedAt?: string;
  error?: string;
};

export type AgentScriptCatalogResponse = {
  scripts: AgentScriptDefinition[];
  runs: AgentScriptRun[];
  activeRunId?: string;
  activeRunIds?: string[];
};
