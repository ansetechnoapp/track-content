import { createApi, fetchBaseQuery } from "@reduxjs/toolkit/query/react";
import type { ChannelComparison, KeywordResearch, VideoAnalysisReport } from "../domain/insights";
import type { ContentIdea, IdeaStatus } from "../domain/ideas";
import type { Platform } from "../domain/platform";
import type { ChangeEvent } from "../lib/change-events";
import type { Snapshot } from "../lib/snapshots";
import type { TrackedChannel } from "../lib/tracked-channels";
import type { RightsStatus, StudioPlan, StudioProjectSummary } from "../domain/studio";
import type { TrackChannelResponse } from "../features/tracking/api-client";
import type { ChannelAuditResponse } from "../features/insights/api-client";
import type { ReferenceComparison } from "../features/niches/niche-api";

type ApiErrorPayload = { error?: string };

export const appApi = createApi({
  reducerPath: "appApi",
  baseQuery: fetchBaseQuery({ baseUrl: "/" }),
  tagTypes: [
    "Channel",
    "ChannelHistory",
    "TrackedChannels",
    "ChannelAudit",
    "Alerts",
    "Ideas",
    "ResearchHistory",
    "StudioProjects",
    "StudioProject",
    "CapCutProjects",
    "NicheComparison",
  ],
  endpoints: (builder) => ({
    trackChannel: builder.mutation<TrackChannelResponse, string>({
      query: (url) => ({
        url: "api/track",
        method: "POST",
        body: { url },
        headers: { "Content-Type": "application/json" },
      }),
      invalidatesTags: (result) => result
        ? [
            { type: "Channel", id: `${result.channel.platform}:${result.channel.channelId}` },
            { type: "ChannelHistory", id: `${result.channel.platform}:${result.channel.channelId}` },
            { type: "TrackedChannels", id: "LIST" },
          ]
        : [{ type: "TrackedChannels", id: "LIST" }],
    }),
    channelHistory: builder.query<Snapshot[], { channelId: string; platform?: Platform }>({
      query: ({ channelId, platform = "youtube" }) => ({ url: `api/history?channelId=${encodeURIComponent(channelId)}&platform=${platform}`, cache: "no-store" }),
      transformResponse: (payload: { snapshots?: Snapshot[] }) => payload.snapshots || [],
      providesTags: (_result, _error, arg) => [{ type: "ChannelHistory", id: `${arg.platform || "youtube"}:${arg.channelId}` }],
    }),
    trackedChannels: builder.query<TrackedChannel[], void>({
      query: () => ({ url: "api/channels", cache: "no-store" }),
      transformResponse: (payload: { channels?: TrackedChannel[] }) => payload.channels || [],
      providesTags: (result) => result
        ? [...result.map((channel) => ({ type: "TrackedChannels" as const, id: `${channel.platform}:${channel.channelId}` })), { type: "TrackedChannels" as const, id: "LIST" }]
        : [{ type: "TrackedChannels", id: "LIST" }],
    }),
    updateTrackedChannel: builder.mutation<TrackedChannel, { channelId: string; platform: Platform; groupName: string }>({
      query: ({ channelId, platform, groupName }) => ({
        url: `api/channels/${encodeURIComponent(channelId)}?platform=${platform}`,
        method: "PATCH",
        body: { groupName },
        headers: { "Content-Type": "application/json" },
      }),
      transformResponse: (payload: { channel: TrackedChannel }) => payload.channel,
      invalidatesTags: (_result, _error, arg) => [
        { type: "TrackedChannels", id: `${arg.platform}:${arg.channelId}` },
        { type: "TrackedChannels", id: "LIST" },
      ],
    }),
    channelAudit: builder.query<ChannelAuditResponse, { channelId: string; platform: Platform }>({
      query: ({ channelId, platform }) => ({ url: `api/audits/channel?channelId=${encodeURIComponent(channelId)}&platform=${platform}`, cache: "no-store" }),
      providesTags: (_result, _error, arg) => [{ type: "ChannelAudit", id: `${arg.platform}:${arg.channelId}` }],
    }),
    alerts: builder.query<ChangeEvent[], void>({
      query: () => ({ url: "api/alerts", cache: "no-store" }),
      transformResponse: (payload: { events?: ChangeEvent[] }) => payload.events || [],
      providesTags: ["Alerts"],
    }),
    markAlertsRead: builder.mutation<void, { ids?: number[] } | void>({
      query: (arg) => ({
        url: "api/alerts",
        method: "PATCH",
        body: { ids: arg?.ids || [] },
        headers: { "Content-Type": "application/json" },
      }),
      invalidatesTags: ["Alerts"],
    }),
    compareChannels: builder.mutation<ChannelComparison, { channelIds: string[]; platform?: Platform }>({
      query: ({ channelIds, platform = "youtube" }) => ({
        url: "api/compare",
        method: "POST",
        body: { channelIds, platform },
        headers: { "Content-Type": "application/json" },
      }),
    }),
    searchKeywords: builder.mutation<KeywordResearch, { query: string; channelIds: string[]; kind?: "keywords" | "trends"; platform?: Platform }>({
      query: ({ query, channelIds, kind = "keywords", platform = "youtube" }) => ({
        url: `api/research/${kind}`,
        method: "POST",
        body: { query, channelIds, platform, language: "fr" },
        headers: { "Content-Type": "application/json" },
      }),
      invalidatesTags: ["ResearchHistory"],
    }),
    contentIdeas: builder.query<ContentIdea[], Platform | void>({
      query: (platform) => ({ url: `api/ideas${platform ? `?platform=${platform}` : ""}`, cache: "no-store" }),
      transformResponse: (payload: { ideas?: ContentIdea[] }) => payload.ideas || [],
      providesTags: (result) => result
        ? [...result.filter((idea) => idea.id !== null).map((idea) => ({ type: "Ideas" as const, id: idea.id as number })), { type: "Ideas" as const, id: "LIST" }]
        : [{ type: "Ideas", id: "LIST" }],
    }),
    generateContentIdeas: builder.mutation<ContentIdea[], { query: string; channelIds: string[]; platform: Platform; audience?: string; channelKey?: string }>({
      query: (body) => ({ url: "api/ideas", method: "POST", body, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { ideas?: ContentIdea[] }) => payload.ideas || [],
      invalidatesTags: [{ type: "Ideas", id: "LIST" }],
    }),
    updateContentIdeaStatus: builder.mutation<ContentIdea, { ideaId: number; status: IdeaStatus }>({
      query: ({ ideaId, status }) => ({ url: `api/ideas/${ideaId}`, method: "PATCH", body: { status }, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { idea: ContentIdea }) => payload.idea,
      invalidatesTags: (_result, _error, arg) => [{ type: "Ideas", id: arg.ideaId }, { type: "Ideas", id: "LIST" }],
    }),
    researchHistory: builder.query<KeywordResearch[], Platform | void>({
      query: (platform) => ({ url: `api/research/history${platform ? `?platform=${platform}` : ""}`, cache: "no-store" }),
      transformResponse: (payload: { searches?: KeywordResearch[] }) => payload.searches || [],
      providesTags: ["ResearchHistory"],
    }),
    analyzeVideo: builder.mutation<VideoAnalysisReport, { url: string }>({
      query: (body) => ({ url: "api/videos/analyze", method: "POST", body, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { report: VideoAnalysisReport }) => payload.report,
    }),
    referenceComparison: builder.mutation<ReferenceComparison, string[]>({
      query: (referenceIds) => ({ url: "api/niches/compare", method: "POST", body: { referenceIds }, headers: { "Content-Type": "application/json" } }),
      invalidatesTags: ["NicheComparison"],
    }),
    studioProjects: builder.query<StudioProjectSummary[], void>({
      query: () => ({ url: "api/studio/projects", cache: "no-store" }),
      transformResponse: (payload: { projects?: StudioProjectSummary[] }) => payload.projects || [],
      providesTags: [{ type: "StudioProjects", id: "LIST" }],
    }),
    studioProject: builder.query<StudioPlan, string>({
      query: (projectId) => ({ url: `api/studio/projects/${encodeURIComponent(projectId)}`, cache: "no-store" }),
      transformResponse: (payload: { plan: StudioPlan }) => payload.plan,
      providesTags: (_result, _error, projectId) => [{ type: "StudioProject", id: projectId }],
    }),
    capcutProjects: builder.query<CapCutInventory, void>({
      query: () => ({
        url: "http://127.0.0.1:8789/api/capcut/control/projects",
        cache: "no-store",
      }),
      transformResponse: (payload: CapCutInventoryResponse): CapCutInventory => ({
        inventoryReady: payload.inventoryReady === true,
        checkedAt: typeof payload.checkedAt === "string" ? payload.checkedAt : "",
        projects: Array.isArray(payload.projects)
          ? payload.projects.flatMap((project) => {
              const draftId = typeof project?.draftId === "string" ? project.draftId.trim() : "";
              const name = typeof project?.name === "string" ? project.name : "";
              return draftId ? [{ draftId, name }] : [];
            })
          : [],
      }),
      providesTags: [{ type: "CapCutProjects", id: "LIST" }],
    }),
    capcutExportPreflight: builder.query<CapCutExportPreflight, { draftId: string; resolution: CapCutExportResolution; quality: CapCutExportQuality }>({
      query: ({ draftId, resolution, quality }) => ({
        url: `http://127.0.0.1:8789/api/capcut/export/projects/${encodeURIComponent(draftId)}/preflight?resolution=${encodeURIComponent(resolution)}&quality=${encodeURIComponent(quality)}`,
        cache: "no-store",
      }),
      transformResponse: (payload: { preflight: CapCutExportPreflight }) => payload.preflight,
    }),
    startCapcutExport: builder.mutation<CapCutExportJob, { draftId: string; resolution: CapCutExportResolution; quality: CapCutExportQuality; rightsConfirmed: boolean }>({
      query: ({ draftId, ...body }) => ({
        url: `http://127.0.0.1:8789/api/capcut/export/projects/${encodeURIComponent(draftId)}/jobs`,
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
      transformResponse: (payload: { job: CapCutExportJob }) => payload.job,
    }),
    capcutExportJob: builder.query<CapCutExportJob, string>({
      query: (jobId) => ({
        url: `http://127.0.0.1:8789/api/capcut/export/jobs/${encodeURIComponent(jobId)}`,
        cache: "no-store",
      }),
      transformResponse: (payload: { job: CapCutExportJob }) => payload.job,
    }),
    cancelCapcutExport: builder.mutation<CapCutExportJob, string>({
      query: (jobId) => ({
        url: `http://127.0.0.1:8789/api/capcut/export/jobs/${encodeURIComponent(jobId)}`,
        method: "DELETE",
      }),
      transformResponse: (payload: { job: CapCutExportJob }) => payload.job,
    }),
    createStudioPlan: builder.mutation<StudioPlan, {
      url: string;
      rightsStatus: RightsStatus;
      rightsNote: string;
      niche: string;
      audience: string;
      ideaContext?: Pick<ContentIdea, "title" | "angle" | "promise" | "format">;
    }>({
      query: (body) => ({ url: "api/studio/plan", method: "POST", body, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { plan: StudioPlan }) => payload.plan,
      invalidatesTags: [{ type: "StudioProjects", id: "LIST" }],
    }),
  }),
});

export const {
  useTrackChannelMutation,
  useChannelHistoryQuery,
  useTrackedChannelsQuery,
  useUpdateTrackedChannelMutation,
  useChannelAuditQuery,
  useAlertsQuery,
  useMarkAlertsReadMutation,
  useCompareChannelsMutation,
  useSearchKeywordsMutation,
  useContentIdeasQuery,
  useGenerateContentIdeasMutation,
  useUpdateContentIdeaStatusMutation,
  useResearchHistoryQuery,
  useAnalyzeVideoMutation,
  useReferenceComparisonMutation,
  useStudioProjectsQuery,
  useStudioProjectQuery,
  useCapcutProjectsQuery,
  useCapcutExportPreflightQuery,
  useStartCapcutExportMutation,
  useCapcutExportJobQuery,
  useCancelCapcutExportMutation,
  useCreateStudioPlanMutation,
} = appApi;

export type { ApiErrorPayload };

export type CapCutInventoryProject = {
  draftId: string;
  name: string;
};

export type CapCutInventoryResponse = {
  projects?: Array<Partial<CapCutInventoryProject>>;
  inventoryReady?: boolean;
  checkedAt?: string;
};

export type CapCutInventory = {
  projects: CapCutInventoryProject[];
  inventoryReady: boolean;
  checkedAt: string;
};

export type CapCutExportResolution = "1080p" | "720p";
export type CapCutExportQuality = "standard" | "high";

export type CapCutExportAuditCheck = {
  name: string;
  status: "passed" | "failed";
  message: string;
  expected: string | number | null;
  actual: string | number | null;
  severity?: "info" | "error";
  repairable?: boolean;
};

export type CapCutExportAudit = {
  status: "pending" | "passed" | "failed";
  checkedAt?: string;
  autoRepairable?: boolean;
  correctionsAvailable?: string[];
  checks?: CapCutExportAuditCheck[];
  errors?: string[];
  warnings?: string[];
  plan?: { status: "passed" | "failed"; checkedAt?: string; autoRepairable?: boolean; correctionsAvailable?: string[]; checks?: CapCutExportAuditCheck[]; errors?: string[]; warnings?: string[] } | null;
  initialPlan?: { status: "passed" | "failed"; checkedAt?: string; autoRepairable?: boolean; correctionsAvailable?: string[]; checks?: CapCutExportAuditCheck[]; errors?: string[]; warnings?: string[] } | null;
  sourceFingerprint?: string;
  output?: {
    status: "passed" | "failed";
    checkedAt?: string;
    checks?: CapCutExportAuditCheck[];
    errors?: string[];
    warnings?: string[];
    media?: { duration: number; hasVideo: boolean; hasAudio: boolean; width: number; height: number; fps?: number; format?: string; sizeBytes: number };
  } | null;
  attempts?: Array<{ number: number; mode: string; startedAt: string; error: string; outputAudit?: { status: "passed" | "failed" } | null }>;
  correctionsApplied?: string[];
};

export type CapCutExportPreflight = {
  draftId: string;
  name: string;
  appVersion: string;
  schemaVersion: number;
  fingerprint: string;
  ready: boolean;
  resolution: CapCutExportResolution;
  quality: CapCutExportQuality;
  width: number;
  height: number;
  fps: number;
  duration: number;
  counts: {
    videoSegments: number;
    audioSegments: number;
    textSegments: number;
    sourceFiles: number;
  };
  supportedFeatures: string[];
  sources: Array<{ name: string; kind: "video" | "audio"; available: boolean; readable?: boolean; hasVideo?: boolean; hasAudio: boolean; duration?: number; width?: number; height?: number; fps?: number }>;
  blockers: string[];
  warnings: string[];
  audit: CapCutExportAudit;
};

export type CapCutExportJobStatus = "queued" | "running" | "verifying" | "completed" | "failed" | "cancelled";

export type CapCutExportJob = {
  jobId: string;
  draftId: string;
  name: string;
  status: CapCutExportJobStatus;
  phase: string;
  progress: number;
  resolution: CapCutExportResolution;
  quality: CapCutExportQuality;
  width: number;
  height: number;
  fps: number;
  duration: number;
  fileName: string;
  fileSizeBytes: number;
  createdAt: string;
  startedAt: string | null;
  completedAt: string | null;
  error: string;
  attemptCount: number;
  correctionsApplied: string[];
  audit: CapCutExportAudit | null;
  downloadUrl: string;
};
