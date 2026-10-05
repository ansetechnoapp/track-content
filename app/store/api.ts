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
import type { ToolArtifact } from "../domain/tools-workspace";
import type { AgentScriptCatalogResponse, AgentScriptRun } from "../domain/agent-scripts";
import type { ContentProductionProject } from "../domain/content-production";
import type { MediaOriginSummary, MediaProjectionRow } from "../domain/content-media";
import type { DynamicTextDraft, DynamicTextTemplate } from "../domain/dynamic-text";
import type { QuizVideoDraft, QuizVideoTemplate } from "../domain/quiz-video";
import type { CompilationTemplate } from "../domain/compilation";
import type {
  AudacityCapcutApplyResult,
  AudacityHealth,
  AudacityLinkPreflight,
  AudacityLinkPreflightRequest,
  AudacityProjectInfo,
  AudacityProjectSummary,
  AudacityWatcher,
  AudioPipelineRun,
  AudioPipelineStatus,
} from "../domain/audacity-pipeline";

type ApiErrorPayload = { error?: string };

export type ProjectRegistryAudit = {
  schemaVersion: 3;
  auditId: string;
  action: "audit";
  operationId: null;
  checkedAt: string;
  status: "in_sync" | "divergent" | "unverified";
  canonicalRegistry: { path: string; status: "available" | "unavailable"; total: number | null; active: number | null; archived: number | null; identitiesReady: boolean | null };
  index: { folderCount: number | null };
  desktopDossiers: { path: string | null; total: number | null; active: number | null; archived: number | null };
  desktopSqlite: { path: string | null; total: number | null; active: number | null; archived: number | null };
  studioD1: { status: "available" | "unavailable"; total: number | null; active: number | null; archived: number | null };
  capcut: { status: "available" | "unavailable"; serviceVersion: string | null; allDrafts: number | null; linkedRegisteredDrafts: number | null };
  findings: string[];
  unavailable: string[];
  mutationGate: { ready: boolean; creationReady?: boolean; reasonCode: string; message: string };
};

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
    "CapCutReuse",
    "NicheComparison",
    "ToolsArtifacts",
    "ContentMedia",
    "ToolsHealth",
    "AgentScripts",
    "ProjectRegistry",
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
    projectRegistryAudit: builder.query<ProjectRegistryAudit, void>({
      query: () => ({ url: "api/project-registry", cache: "no-store" }),
      providesTags: ["ProjectRegistry"],
    }),
    createCanonicalProject: builder.mutation<{ project: ContentProductionProject; receipt: unknown }, {
      title: string; format: string; channel: string; referenceUrl: string; productionIntent: unknown; draftId?: string;
    }>({
      query: (body) => ({ url: "api/project-registry/create", method: "POST", body }),
      invalidatesTags: ["StudioProjects"],
    }),
    studioProject: builder.query<StudioPlan, string>({
      query: (projectId) => ({ url: `api/studio/projects/${encodeURIComponent(projectId)}`, cache: "no-store" }),
      transformResponse: (payload: { plan: StudioPlan }) => payload.plan,
      providesTags: (_result, _error, projectId) => [{ type: "StudioProject", id: projectId }],
    }),
    capcutProjects: builder.query<CapCutInventory, void>({
      query: () => ({
        url: "api/capcut/control/projects",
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
    createEmptyCapcutProject: builder.mutation<EmptyCapcutProject, { title: string; requestId: string }>({
      query: (body) => ({
        url: "http://127.0.0.1:8789/api/capcut/control/projects/create-empty",
        method: "POST",
        body: { ...body, launch: false },
        headers: { "Content-Type": "application/json" },
      }),
      transformResponse: (payload: { project: EmptyCapcutProject }) => payload.project,
      invalidatesTags: [{ type: "CapCutProjects", id: "LIST" }],
    }),
    capcutFrameAnimationProject: builder.query<FrameAnimationProjectReport, string>({
      query: (draftId) => ({ url: `api/capcut/frame-animation/projects/${encodeURIComponent(draftId)}`, cache: "no-store" }),
      transformResponse: (payload: { report: FrameAnimationProjectReport }) => payload.report,
      providesTags: (_result, _error, draftId) => [{ type: "CapCutProjects", id: draftId }],
    }),
    createCompilationJob: builder.mutation<CompilationJob, CompilationJobRequest>({
      query: (body) => ({ url: "api/capcut/compilation/jobs", method: "POST", body, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { job: CompilationJob }) => payload.job,
      invalidatesTags: (_result, _error, arg) => [{ type: "ToolsArtifacts", id: `LIST:${arg.projectId}` }],
    }),
    compilationJob: builder.query<CompilationJob, string>({
      query: (jobId) => ({ url: `api/capcut/compilation/jobs/${encodeURIComponent(jobId)}`, cache: "no-store" }),
      transformResponse: (payload: { job: CompilationJob }) => payload.job,
      providesTags: (_result, _error, jobId) => [{ type: "ToolsArtifacts", id: `compilation:${jobId}` }],
    }),
    capcutVisualVariationProject: builder.query<VisualVariationProjectReport, { projectId: string; draftId: string; contentOrigin?: MediaOriginSummary; reusedMediaIds?: string[] }>({
      query: ({ projectId, draftId }) => ({ url: `http://127.0.0.1:8789/api/capcut/visual-variation/projects/${encodeURIComponent(draftId)}?projectId=${encodeURIComponent(projectId)}`, cache: "no-store" }),
      transformResponse: (payload: { report: VisualVariationProjectReport }) => payload.report,
      providesTags: (_result, _error, arg) => [{ type: "CapCutProjects", id: `visual-variation:${arg.draftId}` }],
    }),
    visualVariationWatcher: builder.query<VisualVariationWatcher | null, string>({
      query: (projectId) => ({ url: `http://127.0.0.1:8789/api/capcut/visual-variation/watchers/${encodeURIComponent(projectId)}`, cache: "no-store" }),
      transformResponse: (payload: { watcher?: VisualVariationWatcher | null }) => payload.watcher || null,
      providesTags: (_result, _error, projectId) => [{ type: "ToolsArtifacts", id: `visual-watcher:${projectId}` }],
    }),
    configureVisualVariationWatcher: builder.mutation<VisualVariationWatcher, VisualVariationWatcherRequest>({
      query: (body) => ({ url: "http://127.0.0.1:8789/api/capcut/visual-variation/watchers", method: "POST", body, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { watcher: VisualVariationWatcher }) => payload.watcher,
      invalidatesTags: (_result, _error, arg) => [{ type: "ToolsArtifacts", id: `visual-watcher:${arg.projectId}` }],
    }),
    acknowledgeVisualVariationWatcher: builder.mutation<VisualVariationWatcher, { projectId: string; draftId: string }>({
      query: ({ projectId, draftId }) => ({ url: `http://127.0.0.1:8789/api/capcut/visual-variation/watchers/${encodeURIComponent(projectId)}`, method: "POST", body: { draftId }, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { watcher: VisualVariationWatcher }) => payload.watcher,
      invalidatesTags: (_result, _error, arg) => [{ type: "ToolsArtifacts", id: `visual-watcher:${arg.projectId}` }],
    }),
    applyVisualVariationMirror: builder.mutation<VisualVariationMirrorResult, VisualVariationMirrorRequest>({
      query: ({ draftId, ...body }) => ({ url: `http://127.0.0.1:8789/api/capcut/visual-variation/projects/${encodeURIComponent(draftId)}/mirror`, method: "POST", body, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { result: VisualVariationMirrorResult }) => payload.result,
      invalidatesTags: (_result, _error, arg) => [{ type: "CapCutProjects", id: `visual-variation:${arg.draftId}` }, { type: "ToolsArtifacts", id: `visual-watcher:${arg.projectId}` }],
    }),
    createVisualVariationRender: builder.mutation<VisualVariationRenderJob, VisualVariationRenderRequest>({
      query: ({ draftId, ...body }) => ({ url: `http://127.0.0.1:8789/api/capcut/visual-variation/projects/${encodeURIComponent(draftId)}/renders`, method: "POST", body, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { render: VisualVariationRenderJob }) => payload.render,
    }),
    visualVariationRender: builder.query<VisualVariationRenderJob, string>({
      query: (renderId) => ({ url: `http://127.0.0.1:8789/api/capcut/visual-variation/renders/${encodeURIComponent(renderId)}`, cache: "no-store" }),
      transformResponse: (payload: { render: VisualVariationRenderJob }) => payload.render,
      providesTags: (_result, _error, renderId) => [{ type: "ToolsArtifacts", id: `visual-render:${renderId}` }],
    }),
    createFrameAnimationSession: builder.mutation<FrameAnimationSession, FrameAnimationSessionRequest>({
      query: (body) => ({ url: "http://127.0.0.1:8789/api/capcut/frame-animation/sessions", method: "POST", body, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { session: FrameAnimationSession }) => payload.session,
    }),
    frameAnimationSession: builder.query<FrameAnimationSession, string>({
      query: (sessionId) => ({ url: `http://127.0.0.1:8789/api/capcut/frame-animation/sessions/${encodeURIComponent(sessionId)}`, cache: "no-store" }),
      transformResponse: (payload: { session: FrameAnimationSession }) => payload.session,
    }),
    renderFrameAnimation: builder.mutation<FrameAnimationRenderJob, { sessionId: string } & FrameAnimationRenderSettings>({
      query: ({ sessionId, ...body }) => ({ url: `http://127.0.0.1:8789/api/capcut/frame-animation/sessions/${encodeURIComponent(sessionId)}/renders`, method: "POST", body, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { render: FrameAnimationRenderJob }) => payload.render,
    }),
    frameAnimationRender: builder.query<FrameAnimationRenderJob, string>({
      query: (renderId) => ({ url: `http://127.0.0.1:8789/api/capcut/frame-animation/renders/${encodeURIComponent(renderId)}`, cache: "no-store" }),
      transformResponse: (payload: { render: FrameAnimationRenderJob }) => payload.render,
      providesTags: (_result, _error, renderId) => [{ type: "ToolsArtifacts", id: `frame-animation:${renderId}` }],
    }),
    insertFrameAnimation: builder.mutation<FrameAnimationInsertionResult, { renderId: string; outputTitle: string; insertAt?: number; replaceLinkedDraftId?: string }>({
      query: ({ renderId, ...body }) => ({ url: `http://127.0.0.1:8789/api/capcut/frame-animation/renders/${encodeURIComponent(renderId)}/insert`, method: "POST", body, headers: { "Content-Type": "application/json" } }),
      transformResponse: (payload: { result: FrameAnimationInsertionResult }) => payload.result,
      invalidatesTags: [{ type: "CapCutProjects", id: "LIST" }],
    }),
    capcutReuseReport: builder.query<CapCutReuseReport, string>({
      query: (draftId) => ({
        url: `api/capcut/reuse/projects/${encodeURIComponent(draftId)}/report`,
        cache: "no-store",
      }),
      transformResponse: (payload: { report: CapCutReuseReport }) => payload.report,
      providesTags: (_result, _error, draftId) => [{ type: "CapCutReuse", id: draftId }],
    }),
    toolsArtifacts: builder.query<ToolArtifact[], { projectId: string }>({
      query: ({ projectId }) => ({
        url: "api/tools/artifacts?projectId=" + encodeURIComponent(projectId),
        cache: "no-store",
      }),
      transformResponse: (payload: { artifacts?: unknown }) => {
        if (!Array.isArray(payload?.artifacts)) {
          throw new Error("Le registre local des résultats a renvoyé un format inattendu.");
        }
        return payload.artifacts as ToolArtifact[];
      },
      providesTags: (result, _error, arg) => result
        ? [
            ...result.map((artifact) => ({ type: "ToolsArtifacts" as const, id: artifact.artifactId })),
            { type: "ToolsArtifacts" as const, id: "LIST:" + arg.projectId },
          ]
        : [{ type: "ToolsArtifacts" as const, id: "LIST:" + arg.projectId }],
    }),
    agentScripts: builder.query<AgentScriptCatalogResponse, { projectId: string }>({
      query: ({ projectId }) => ({
        url: "api/agent-scripts?projectId=" + encodeURIComponent(projectId),
        cache: "no-store",
      }),
      transformResponse: (payload: Partial<AgentScriptCatalogResponse>) => ({
        scripts: Array.isArray(payload.scripts) ? payload.scripts : [],
        runs: Array.isArray(payload.runs) ? payload.runs : [],
      }),
      providesTags: (_result, _error, arg) => [{ type: "AgentScripts", id: "LIST:" + arg.projectId }],
    }),
    startAgentScript: builder.mutation<AgentScriptRun, {
      projectId: string;
      scriptId: string;
      inputs?: Record<string, string>;
      dryRun?: boolean;
    }>({
      query: ({ projectId, ...body }) => ({
        url: "api/agent-scripts?projectId=" + encodeURIComponent(projectId),
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
      transformResponse: (payload: { run: AgentScriptRun }) => payload.run,
      invalidatesTags: (_result, _error, arg) => [{ type: "AgentScripts", id: "LIST:" + arg.projectId }],
    }),
    cancelAgentScript: builder.mutation<AgentScriptRun, { projectId: string; runId: string }>({
      query: ({ projectId, runId }) => ({
        url: "api/agent-scripts/runs/" + encodeURIComponent(runId) + "?projectId=" + encodeURIComponent(projectId),
        method: "POST",
        headers: { "Content-Type": "application/json" },
      }),
      transformResponse: (payload: { run: AgentScriptRun }) => payload.run,
      invalidatesTags: (_result, _error, arg) => [{ type: "AgentScripts", id: "LIST:" + arg.projectId }],
    }),
    createToolsArtifact: builder.mutation<ToolArtifact, {
      projectId: string;
      toolId: ToolArtifact["toolId"];
      name: string;
      kind: ToolArtifact["kind"];
      mimeType: string;
      data: unknown;
      prompt?: string;
      metadata?: ToolArtifact["metadata"];
      artifactId?: string;
    }>({
      query: ({ projectId, ...body }) => ({
        url: "api/tools/artifacts?projectId=" + encodeURIComponent(projectId),
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
      transformResponse: (payload: { artifact: ToolArtifact }) => payload.artifact,
      invalidatesTags: (_result, _error, arg) => [{ type: "ToolsArtifacts", id: "LIST:" + arg.projectId }],
    }),
    renderDynamicText: builder.mutation<{
      renderId: string;
      fileName: string;
      size: number;
      width: number;
      height: number;
      quality: "preview" | "final";
      durationSeconds: number;
      downloadUrl: string;
      previewUrl: string;
      requestId: string;
    }, { projectId: string; quality: "preview" | "final"; draft: DynamicTextDraft; template: DynamicTextTemplate }>({
      query: (body) => ({
        url: "api/dynamic-text/render",
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
    }),
    createHyperFramesRender: builder.mutation<HyperFramesRender, { projectId: string; quality: "preview" | "final" }>({
      query: (body) => ({
        url: "api/hyperframes/render",
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
      transformResponse: (payload: { render: HyperFramesRender }) => payload.render,
    }),
    hyperFramesRender: builder.query<HyperFramesRender, string>({
      query: (renderId) => ({ url: `api/hyperframes/render/${encodeURIComponent(renderId)}`, cache: "no-store" }),
      transformResponse: (payload: { render: HyperFramesRender }) => payload.render,
      providesTags: (_result, _error, renderId) => [{ type: "ToolsArtifacts", id: `hyperframes:${renderId}` }],
    }),
    createVectorizeSourceFromCapcut: builder.mutation<
      { source: { sourceId: string; projectId: string; fileName: string; bytes: number; mimeType: string } },
      { projectId: string; mediaId: string }
    >({
      query: (body) => ({
        url: "api/vectorize/source-capcut",
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
    }),
    createVectorizeJob: builder.mutation<
      VectorizeJob,
      { projectId: string; sourceId: string; profile: string; animate?: boolean; prompt?: string }
    >({
      query: (body) => ({
        url: "api/vectorize/jobs",
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
      transformResponse: (payload: { job: VectorizeJob }) => payload.job,
      invalidatesTags: ["ToolsArtifacts"],
    }),
    vectorizeJobs: builder.query<VectorizeJob[], string>({
      query: (projectId) => ({ url: `api/vectorize/jobs?projectId=${encodeURIComponent(projectId)}`, cache: "no-store" }),
      transformResponse: (payload: { jobs: VectorizeJob[] }) => payload.jobs,
      providesTags: ["ToolsArtifacts"],
    }),
    vectorizeJob: builder.query<VectorizeJob, string>({
      query: (jobId) => ({ url: `api/vectorize/jobs/${encodeURIComponent(jobId)}`, cache: "no-store" }),
      transformResponse: (payload: { job: VectorizeJob }) => payload.job,
      providesTags: (_result, _error, jobId) => [{ type: "ToolsArtifacts", id: `vectorize:${jobId}` }],
    }),
    vectorizeDraftImages: builder.query<VectorizeDraftImages, { draftId: string }>({
      // passe par le proxy même origine : fiabilité CORS (voir mémoire 2026-09-13)
      query: ({ draftId }) => ({
        url: `api/capcut/vectorize/projects/${encodeURIComponent(draftId)}/images`,
        cache: "no-store",
      }),
    }),
    exportVectorizeTrack: builder.mutation<
      VectorizeTrackExportResult,
      { draftId: string; jobId: string; projectId: string; trackName?: string }
    >({
      // écriture de timeline : proxy même origine, qui transmet X-Track-Owner
      query: ({ draftId, ...body }) => ({
        url: `api/capcut/vectorize/projects/${encodeURIComponent(draftId)}/export-track`,
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
    }),
    renderQuizVideo: builder.mutation<{
      renderId: string;
      fileName: string;
      size: number;
      width: number;
      height: number;
      quality: "preview" | "final";
      durationSeconds: number;
      downloadUrl: string;
      previewUrl: string;
      requestId: string;
    }, { projectId: string; quality: "preview" | "final"; draft: QuizVideoDraft; template: QuizVideoTemplate }>({
      query: (body) => ({
        url: "api/quiz-video/render",
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
    }),
    toolsHealth: builder.query<ToolsHealth, void>({
      query: () => ({ url: "api/tools/health", cache: "no-store" }),
      providesTags: ["ToolsHealth"],
    }),
    contentProductionMedia: builder.query<MediaProjectionRow[], { projectId?: string; classification?: string; origin?: string; detail?: string; treatment?: string; surface?: string } | void>({
      query: (filters = {}) => {
        const params = new URLSearchParams();
        for (const [key, value] of Object.entries(filters || {})) if (value) params.set(key, String(value));
        const query = params.toString();
        return { url: `api/content-production/media${query ? `?${query}` : ""}`, cache: "no-store" };
      },
      transformResponse: (payload: { media?: MediaProjectionRow[] }) => Array.isArray(payload.media) ? payload.media : [],
      providesTags: (result) => result
        ? [...result.slice(0, 100).map((row) => ({ type: "ContentMedia" as const, id: `media:${row.ownerUserId}:${row.projectId}:${row.mediaId}` })), { type: "ContentMedia" as const, id: "media:LIST" }]
        : [{ type: "ContentMedia" as const, id: "media:LIST" }],
    }),
    capcutCaptionConversionPreflight: builder.query<CapCutCaptionConversionPreflight, string>({
      query: (draftId) => ({
        url: `api/capcut/caption-conversion/projects/${encodeURIComponent(draftId)}/preflight`,
        cache: "no-store",
      }),
      transformResponse: (payload: { preflight: CapCutCaptionConversionPreflight }) => payload.preflight,
      providesTags: (_result, _error, draftId) => [{ type: "CapCutReuse", id: draftId }],
    }),
    convertCapcutCaptions: builder.mutation<CapCutCaptionConversionResult, { draftId: string; operationId?: string }>({
      query: ({ draftId, ...body }) => ({
        url: `api/capcut/caption-conversion/projects/${encodeURIComponent(draftId)}/apply`,
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
      transformResponse: (payload: { result: CapCutCaptionConversionResult }) => payload.result,
      invalidatesTags: (_result, _error, arg) => [
        { type: "CapCutProjects", id: "LIST" },
        { type: "CapCutReuse", id: arg.draftId },
      ],
    }),
    capcutExportPreflight: builder.query<CapCutExportPreflight, { draftId: string; resolution: CapCutExportResolution; quality: CapCutExportQuality; mode: CapCutExportMode }>({
      query: ({ draftId, resolution, quality, mode }) => ({
        url: `http://127.0.0.1:8789/api/capcut/export/projects/${encodeURIComponent(draftId)}/preflight?resolution=${encodeURIComponent(resolution)}&quality=${encodeURIComponent(quality)}&mode=${encodeURIComponent(mode)}`,
        cache: "no-store",
      }),
      transformResponse: (payload: { preflight: CapCutExportPreflight }) => payload.preflight,
    }),
    capcutExportLatest: builder.query<CapCutExportJob | null, { draftId: string; resolution: CapCutExportResolution; quality: CapCutExportQuality; mode: CapCutExportMode }>({
      query: ({ draftId, resolution, quality, mode }) => ({
        url: `http://127.0.0.1:8789/api/capcut/export/projects/${encodeURIComponent(draftId)}/jobs/latest?resolution=${encodeURIComponent(resolution)}&quality=${encodeURIComponent(quality)}&mode=${encodeURIComponent(mode)}`,
        cache: "no-store",
      }),
      transformResponse: (payload: { job: CapCutExportJob | null }) => payload.job || null,
    }),
    startCapcutExport: builder.mutation<CapCutExportJob, { draftId: string; resolution: CapCutExportResolution; quality: CapCutExportQuality; mode: CapCutExportMode; rightsConfirmed: boolean }>({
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
    // ——— Passerelle Audacity + pipeline audio ———————————————————————
    audacityProjects: builder.query<AudacityProjectSummary[], void>({
      query: () => ({ url: "api/audacity/projects", cache: "no-store" }),
      transformResponse: (payload: { projects: AudacityProjectSummary[] }) => payload.projects || [],
      providesTags: [{ type: "ToolsHealth" as const, id: "audacity-projects" }],
    }),
    audacityHealth: builder.query<AudacityHealth, void>({
      query: () => ({ url: "api/audacity/health", cache: "no-store" }),
    }),
    audacityLinkPreflight: builder.mutation<AudacityLinkPreflight, AudacityLinkPreflightRequest>({
      query: (body) => ({ url: "api/audacity/link/preflight", method: "POST", body, headers: { "Content-Type": "application/json" } }),
    }),
    configureAudacityWatcher: builder.mutation<AudacityWatcher, Record<string, unknown>>({
      query: (body) => ({ url: "api/audacity/watchers", method: "POST", body, headers: { "Content-Type": "application/json" } }),
      invalidatesTags: [{ type: "ToolsHealth" as const, id: "audacity-projects" }],
    }),
    audacityProjectInfo: builder.query<AudacityProjectInfo, { projectPath: string; appVersion?: string }>({
      query: ({ projectPath, appVersion }) => ({ url: `api/audacity/projects/info?projectPath=${encodeURIComponent(projectPath)}${appVersion ? `&appVersion=${encodeURIComponent(appVersion)}` : ""}`, cache: "no-store" }),
      transformResponse: (payload: { project: AudacityProjectInfo }) => payload.project,
    }),
    audioPipelineStatus: builder.query<AudioPipelineStatus, { projectId: string; refetchMs?: number }>({
      query: ({ projectId }) => ({ url: `api/audio-pipeline/status?projectId=${encodeURIComponent(projectId)}`, cache: "no-store" }),
      providesTags: (_result, _error, arg) => [{ type: "ToolsHealth" as const, id: `audio-pipeline-${arg.projectId}` }],
    }),
    approveAudioPipelineRun: builder.mutation<{ run: AudioPipelineRun }, { projectId: string; runId: string; variantProfile: string | null; audioApproved: boolean; transcriptionApproved: boolean }>({
      query: ({ runId, variantProfile, audioApproved, transcriptionApproved }) => ({
        url: `api/audio-pipeline/runs/${encodeURIComponent(runId)}/approve`,
        method: "POST",
        body: { variantProfile, audioApproved, transcriptionApproved },
        headers: { "Content-Type": "application/json" },
      }),
      invalidatesTags: (_result, _error, arg) => [{ type: "ToolsHealth" as const, id: `audio-pipeline-${arg.projectId}` }],
    }),
    applyAudioPipelineRunToCapcut: builder.mutation<{ result: AudacityCapcutApplyResult }, { runId: string; projectId: string; title: string; draftId: string; variantProfile: string }>({
      query: ({ runId, ...body }) => ({
        url: `api/audio-pipeline/runs/${encodeURIComponent(runId)}/capcut/apply`,
        method: "POST",
        body,
        headers: { "Content-Type": "application/json" },
      }),
      invalidatesTags: (_result, _error, arg) => [{ type: "ToolsHealth" as const, id: `audio-pipeline-${arg.projectId}` }],
    }),
  }),
});

export const {
  useAudacityProjectsQuery,
  useAudacityHealthQuery,
  useAudacityLinkPreflightMutation,
  useConfigureAudacityWatcherMutation,
  useAudacityProjectInfoQuery,
  useAudioPipelineStatusQuery,
  useApproveAudioPipelineRunMutation,
  useApplyAudioPipelineRunToCapcutMutation,
  useCreateVectorizeSourceFromCapcutMutation,
  useCreateVectorizeJobMutation,
  useVectorizeJobsQuery,
  useVectorizeJobQuery,
  useVectorizeDraftImagesQuery,
  useExportVectorizeTrackMutation,
} = appApi;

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
  useProjectRegistryAuditQuery,
  useCreateCanonicalProjectMutation,
  useStudioProjectQuery,
  useCapcutProjectsQuery,
  useCreateEmptyCapcutProjectMutation,
  useCapcutFrameAnimationProjectQuery,
  useCreateCompilationJobMutation,
  useCompilationJobQuery,
  useCreateHyperFramesRenderMutation,
  useHyperFramesRenderQuery,
  useCapcutVisualVariationProjectQuery,
  useLazyCapcutVisualVariationProjectQuery,
  useVisualVariationWatcherQuery,
  useConfigureVisualVariationWatcherMutation,
  useAcknowledgeVisualVariationWatcherMutation,
  useApplyVisualVariationMirrorMutation,
  useCreateVisualVariationRenderMutation,
  useVisualVariationRenderQuery,
  useCreateFrameAnimationSessionMutation,
  useFrameAnimationSessionQuery,
  useRenderFrameAnimationMutation,
  useFrameAnimationRenderQuery,
  useInsertFrameAnimationMutation,
  useCapcutReuseReportQuery,
  useContentProductionMediaQuery,
  useToolsArtifactsQuery,
  useCreateToolsArtifactMutation,
  useAgentScriptsQuery,
  useStartAgentScriptMutation,
  useCancelAgentScriptMutation,
  useRenderDynamicTextMutation,
  useRenderQuizVideoMutation,
  useToolsHealthQuery,
  useCapcutCaptionConversionPreflightQuery,
  useConvertCapcutCaptionsMutation,
  useCapcutExportPreflightQuery,
  useCapcutExportLatestQuery,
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

export type EmptyCapcutProject = {
  projectPath: string;
  draftId: string;
  timelineId: string;
  name: string;
  durationSeconds: number;
  videoTrackCount: number;
  audioTrackCount: number;
  launched: boolean;
  executable: string;
  rootMetadataBackup?: string;
};

export type CompilationSegment = {
  mediaId: string;
  sourceName: string;
  sourceStart: number;
  sourceDuration: number;
  targetStart: number;
  targetDuration: number;
};

export type CompilationJobRequest = {
  projectId: string;
  draftId: string;
  mediaIds: string[];
  duration: number;
  outputTitle?: string;
  template: CompilationTemplate;
};

export type CompilationJob = {
  jobId: string;
  projectId: string;
  draftId: string;
  status: "queued" | "running" | "completed" | "failed";
  phase: string;
  progress: number;
  duration: number;
  template: CompilationTemplate;
  mediaIds: string[];
  segments: CompilationSegment[];
  outputTitle: string;
  fileName: string;
  copy: { draftId: string; name: string; projectPath: string } | null;
  error: string;
  createdAt: string;
  completedAt: string | null;
};

export type HyperFramesRender = {
  jobId: string;
  projectId: string;
  status: "queued" | "running" | "completed" | "failed";
  phase: string;
  progress: number;
  quality: "preview" | "final";
  output: { mp4Url: string; webmUrl: string; fileName: string } | null;
  error: string;
  createdAt: string;
  completedAt: string | null;
};

// Métadonnées de job vectorize uniquement (règle Redux : aucun binaire, aucune
// URL temporaire, aucune image/vidéo dans le store ; les fichiers restent sur
// disque et sont servis par la route de téléchargement protégée).
export type VectorizeJobStatus =
  | "queued"
  | "running"
  | "cleaning"
  | "optimizing"
  | "rendering"
  | "completed"
  | "failed";

export type VectorizeSvgStats = {
  paths: number;
  points: number;
  bytes: number;
  groups: string[];
};

export type VectorizeJob = {
  jobId: string;
  projectId: string;
  ownerId: string;
  status: VectorizeJobStatus;
  phase: string;
  progress: number;
  profile: string;
  colors: { distinctColors: number; verdict: string; warning: string; width: number; height: number } | null;
  traced: VectorizeSvgStats | null;
  cleaned: VectorizeSvgStats | null;
  optimized: VectorizeSvgStats | null;
  mp4: { codec: string; width: number; height: number; fps: string; durationSeconds: number; bytes: number } | null;
  prompt: string;
  warning: string;
  error: string;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
  downloadUrls: {
    sourceUrl: string;
    svgUrl: string;
    cleanedSvgUrl: string;
    tracedSvgUrl: string;
    mp4Url: string;
    reportUrl: string;
    poseUrlTemplate: string;
  } | null;
};

// Ressources internes du brouillon CapCut lié : aucune importation externe,
// seules les images/vidéos réellement présentes dans le projet courant.
export type VectorizeDraftImage = {
  mediaId: string;
  kind: "photo" | "video";
  fileName: string;
  path: string;
  width: number;
  height: number;
  duration: number;
  available: boolean;
};

export type VectorizeDraftImages = {
  draftId: string;
  name: string;
  images: VectorizeDraftImage[];
  fingerprint: string;
  checkedAt: string;
};

export type VectorizeTrackExportResult = {
  draftId: string;
  name: string;
  projectPath: string;
  created: boolean;
  idempotent: boolean;
  track: { id: string; name: string; type: string };
  inserted: { start: number; duration: number } | null;
  mediaPath: string;
  audit: {
    existingTracksUntouched: boolean;
    appendedTrack: boolean;
    idempotent: boolean;
    mediaEmbeddedInDraft: boolean;
    timelineMirrorsInSync: boolean;
  };
};

export type FrameAnimationOccurrence = {
  materialId: string;
  trackId: string;
  trackIndex: number;
  segmentIndex: number;
  sourceStart: number;
  sourceDuration: number;
  targetStart: number;
  targetDuration: number;
  speed: number;
  reverse: boolean;
  visible: boolean;
  transform: { scaleX: number; scaleY: number; x: number; y: number; rotation: number; opacity: number; flipX: boolean; flipY: boolean };
  warnings: string[];
};

export type FrameAnimationMedia = {
  mediaId: string;
  name: string;
  fileName: string;
  path: string;
  available: boolean;
  readable: boolean;
  duration: number;
  width: number;
  height: number;
  occurrenceCount: number;
  occurrences: FrameAnimationOccurrence[];
  blockers: string[];
  warnings: string[];
};

export type FrameAnimationProjectReport = {
  draftId: string;
  name: string;
  projectPath: string;
  duration: number;
  fps: number;
  width: number;
  height: number;
  media: FrameAnimationMedia[];
  blockers: string[];
  warnings: string[];
  checkedAt: string;
};

export type FrameAnimationTemplatePayload = {
  version: 1;
  id: string;
  name: string;
  layout: string;
  order: string;
  motion: string;
  transition: string;
  intensity: number;
  background: string;
  accent: string;
  gap: number;
  heroCount: number;
};

export type FrameAnimationSessionRequest = {
  draftId: string;
  mediaIds: string[];
  mode: "single" | "multi" | "batch";
  captureCount?: number;
  captureDensity?: "auto" | "manual";
  duration: number;
  audio: boolean;
  template: FrameAnimationTemplatePayload;
};

export type FrameAnimationCapture = {
  frameId: string;
  mediaId: string;
  index: number;
  timestamp: number;
  sourceTimestamp: number;
  url: string;
  fileName: string;
};

export type FrameAnimationSession = {
  sessionId: string;
  draftId: string;
  mode: "single" | "multi" | "batch";
  captureCount: number;
  duration: number;
  audio: boolean;
  template: FrameAnimationTemplatePayload;
  captures: FrameAnimationCapture[];
  mediaIds: string[];
  status: "queued" | "capturing" | "ready" | "failed";
  progress: number;
  error: string;
  createdAt: string;
};

export type FrameAnimationRenderSettings = {
  outputTitle?: string;
  insertAt?: number;
  /** Snapshot of the editor template at render time; avoids a stale session template. */
  template?: FrameAnimationTemplatePayload;
};

export type FrameAnimationRenderJob = {
  renderId: string;
  sessionId: string;
  status: "queued" | "rendering" | "completed" | "failed";
  progress: number;
  duration: number;
  outputs: Array<{ mediaId: string; fileName: string; duration: number; previewUrl: string; downloadUrl: string }>;
  fileName: string;
  previewUrl: string;
  downloadUrl: string;
  error: string;
  createdAt: string;
};

export type FrameAnimationInsertionResult = {
  safeCopy: boolean;
  source: { draftId: string; name: string; projectPath: string };
  copy: { draftId: string; name: string; projectPath: string };
  inserted: Array<{ fileName: string; start: number; duration: number }>;
  audit: { originalUnchanged: boolean; mirrorsInSync: boolean };
};

export type VisualVariationOccurrence = {
  trackIndex: number;
  segmentIndex: number;
  segmentId: string;
  materialId: string;
  targetStart: number;
  targetDuration: number;
  visible: boolean;
  horizontal: boolean;
};

export type VisualVariationMedia = {
  mediaId: string;
  name: string;
  fileName: string;
  path: string;
  available: boolean;
  duration: number;
  width: number;
  height: number;
  occurrenceCount: number;
  mirrored: boolean;
  occurrences: VisualVariationOccurrence[];
};

export type VisualVariationProjectReport = {
  draftId: string;
  name: string;
  projectPath: string;
  duration: number;
  fps: number;
  width: number;
  height: number;
  sourceFingerprint: string;
  media: VisualVariationMedia[];
  filters: string[];
  checkedAt: string;
};

export type VisualVariationWatcher = {
  watcherId: string;
  projectId: string;
  draftId: string;
  title: string;
  contentOrigin: MediaOriginSummary;
  reusedMediaIds: string[];
  enabled: boolean;
  status: string;
  lastSourceFingerprint: string;
  pendingFingerprint: string;
  stableCount: number;
  pendingLink: { draftId: string; name: string; projectPath: string; operationId: string } | null;
  lastResult: VisualVariationMirrorResult | null;
  error: string;
  updatedAt: string;
};

export type VisualVariationWatcherRequest = {
  projectId: string;
  draftId: string;
  title: string;
  contentOrigin: MediaOriginSummary;
  reusedMediaIds: string[];
  enabled: boolean;
};

export type VisualVariationMirrorRequest = {
  projectId: string;
  draftId: string;
  title: string;
  contentOrigin: MediaOriginSummary;
  reusedMediaIds: string[];
  desiredHorizontal?: boolean;
};

export type VisualVariationMirrorResult = {
  operationId: string;
  safeCopy: boolean;
  alreadyApplied: boolean;
  status: string;
  source: { draftId: string; name: string; projectPath: string; fingerprint: string };
  copy: { draftId: string; name: string; projectPath: string; fingerprint: string } | null;
  mirror: { desiredHorizontal: boolean; mediaIds: string[]; changedSegmentCount: number; targetedSegmentCount: number };
  audit: { originalUnchanged: boolean; timelinesInSync: boolean; verified?: boolean };
};

export type VisualVariationRenderRequest = {
  projectId: string;
  draftId: string;
  contentOrigin: MediaOriginSummary;
  reusedMediaIds: string[];
  mediaIds?: string[];
  recipeId: "reframe-soft" | "warm" | "cool" | "soft-contrast";
};

export type VisualVariationRenderJob = {
  jobId: string;
  draftId: string;
  name: string;
  recipeId: VisualVariationRenderRequest["recipeId"];
  status: "queued" | "running" | "completed" | "failed";
  phase: string;
  progress: number;
  outputs: Array<{ mediaId: string; sourceName: string; fileName: string; sizeBytes: number; previewUrl: string; downloadUrl: string }>;
  error: string;
  createdAt: string;
  completedAt: string | null;
};

export type ToolsHealthService = {
  id: string;
  label: string;
  ready: boolean;
  detail: string;
  activeJobs: number;
};

export type ToolsHealth = {
  services: ToolsHealthService[];
  ready: boolean;
  checkedAt: string;
};

export type CapCutReuseStatus = "ready" | "partial" | "unknown" | "invalid";

export type CapCutReuseSource = {
  name: string;
  path: string;
  available: boolean;
  readable: boolean;
  hasVideo: boolean;
  hasAudio: boolean;
  duration: number;
  width: number;
  height: number;
  fps: number;
};

export type CapCutReusePortableEntry = {
  kind: "video-segment" | "audio-segment" | "automatic-caption" | "text";
  trackIndex: number;
  segmentIndex: number;
  targetStart: number;
  targetDuration: number;
  value?: string;
  source?: CapCutReuseSource;
  style?: {
    fontSize: number;
    color: string;
    textAlpha: number;
    backgroundColor: string;
    backgroundAlpha: number;
    borderColor: string;
    borderWidth: number;
    x: number;
    y: number;
  };
  automaticCaption?: boolean;
  templateId?: string | null;
  sourceStart?: number;
  sourceDuration?: number;
  speed?: number;
  volume?: number;
  transform?: Record<string, number | boolean>;
};

export type CapCutReuseNonPortableEntry = {
  kind: string;
  group: string;
  id: string;
  name: string;
  status: "left-intact";
  reason: string;
};

export type CapCutReuseUnknownEntry = {
  kind: string;
  group?: string;
  count?: number;
  trackIndex?: number;
  segmentIndex?: number;
  materialId?: string;
  id?: string;
  version?: number;
  expected?: number;
  type?: string;
  status: "unknown";
};

export type CapCutReuseReport = {
  manifestVersion: number;
  generatedAt: string;
  status: CapCutReuseStatus;
  sourceFingerprint: string;
  project: {
    draftId: string;
    name: string;
    appVersion: string;
    schemaVersion: number;
    duration: number;
    fps: number;
    width: number;
    height: number;
  };
  counts: {
    portable: number;
    videoSegments: number;
    audioSegments: number;
    textSegments: number;
    automaticCaptions: number;
    nonPortable: number;
    unknown: number;
    sourceFiles: number;
  };
  portable: CapCutReusePortableEntry[];
  nonPortable: CapCutReuseNonPortableEntry[];
  unknown: CapCutReuseUnknownEntry[];
  blockers: string[];
  warnings: string[];
  policy: string;
};

export type CapCutCaptionConversionPreflight = {
  draftId: string;
  name: string;
  projectPath: string;
  duration: number;
  fps: number;
  schemaVersion: number;
  timelineCount: number;
  sourceFingerprint: string;
  captionSignature: string;
  targetTrackName: string;
  existingTrackId: string;
  needsSimpleTextRepair: boolean;
  captionMaterialCount: number;
  captionSegmentCount: number;
  capcut: { open: boolean; processes: string[]; detectable: boolean };
  ready: boolean;
};

export type CapCutCaptionConversionResult = {
  operationId: string;
  target: {
    draftId: string;
    name: string;
    projectPath: string;
    fingerprint: string;
  };
  track: {
    id: string;
    name: string;
    type: "text";
    created: boolean;
    segmentCount: number;
  };
  conversion: {
    timelineCount: number;
    captionMaterialCount: number;
    captionSegmentCount: number;
    audit: {
      ok: boolean;
      mirrorsInSync: boolean;
      existingTracksUntouched: boolean;
      existingTracksPreserved: boolean;
      appendedTrack: boolean;
      sourceCaptionsPreserved: boolean;
      sourceCaptionSegmentsHidden: boolean;
      proMarkersCleared: boolean;
      automaticCaptionsRemaining: number;
      changedFields: string[];
    };
  };
};

export type CapCutExportResolution = "1080p" | "720p";
export type CapCutExportQuality = "standard" | "high";
export type CapCutExportMode = "strict";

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
  mode: CapCutExportMode;
  fidelity: "strict-compatible" | "exact-engine-required";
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
    automaticCaptions: number;
    sourceFiles: number;
  };
  supportedFeatures: string[];
  unsupportedFeatures: string[];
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
  mode: CapCutExportMode;
  fidelity: "strict-compatible";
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
