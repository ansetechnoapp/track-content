import type { Platform } from "./platform";

export type IdeaStatus = "new" | "to_test" | "produced" | "published" | "discarded";

export type ContentIdea = {
  id: number | null;
  ownerUserId?: string;
  platform: Platform;
  title: string;
  angle: string;
  audience: string;
  promise: string;
  format: string;
  hook: string;
  structure: string[];
  reason: string;
  sourceProfileIds: string[];
  sourceVideoIds: string[];
  keywords: string[];
  competition: "faible" | "modérée" | "forte" | "inconnue";
  originalityRisk: "faible" | "à vérifier" | "élevé";
  status: IdeaStatus;
  createdAt: string;
  updatedAt: string;
};

