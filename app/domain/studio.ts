export type RightsStatus = "owned" | "licensed" | "public-domain" | "permission-pending" | "unknown";

export type StudioPlanStatus = "ready_for_review" | "blocked";

export type StudioAutomationOwner = "automatique" | "local" | "humain";

export type StudioAutomationStep = {
  id: string;
  label: string;
  owner: StudioAutomationOwner;
  action: string;
  output: string;
  gate: string;
};

export type StudioStrategy = {
  methodName: string;
  objective: string;
  cadence: string;
  pillars: string[];
  steps: StudioAutomationStep[];
  nonNegotiables: string[];
};

export type StudioStoryboardScene = {
  timecode: string;
  purpose: string;
  visual: string;
  narration: string;
};

export type StudioCheck = {
  label: string;
  detail: string;
  required: boolean;
};

export type StudioPlan = {
  projectId: string;
  status: StudioPlanStatus;
  createdAt: string;
  rightsStatus: RightsStatus;
  rightsNote: string;
  blockingReasons: string[];
  source: {
    videoId: string;
    url: string;
    title: string;
    channelName: string | null;
    publishedAt: string | null;
    durationSeconds: number | null;
    thumbnail: string;
    descriptionExcerpt: string;
    captionsAvailable: boolean;
  };
  brief: {
    niche: string;
    audience: string;
    originalAngle: string;
    promise: string;
    differentiator: string;
  };
  strategy: StudioStrategy;
  script: string;
  storyboard: StudioStoryboardScene[];
  assetChecklist: string[];
  checks: StudioCheck[];
  nextActions: string[];
  sourcePolicy: string;
};

export type StudioProjectSummary = {
  projectId: string;
  status: StudioPlanStatus;
  rightsStatus: RightsStatus;
  createdAt: string;
  updatedAt: string;
  sourceTitle: string;
  sourceUrl: string;
  niche: string;
  audience: string;
};

export const RIGHTS_STATUS_LABELS: Record<RightsStatus, string> = {
  owned: "Je possède les droits",
  licensed: "Licence vérifiée",
  "public-domain": "Domaine public",
  "permission-pending": "Autorisation en attente",
  unknown: "Droits inconnus",
};
