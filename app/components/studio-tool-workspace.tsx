"use client";

import type {
  ContentProductionProject,
  CapCutDraftLink,
} from "../domain/content-production";
import {
  mediaOriginSummary,
  type ContentMediaRecord,
} from "../domain/content-media";
import type {
  StudioRoute,
  StudioTool,
} from "../features/studio/studio-session";
import type { AudioPipelineWorkspaceProps } from "./audio-pipeline-workspace";
import {
  AgentScriptManager,
  AudioPipelineWorkspace,
  CapCutCompilationBuilder,
  CapCutControlRoom,
  CapCutFrameAnimationStudio,
  CapCutReuseStudio,
  CapCutSpeechStudio,
  ContentMediaClassifier,
  DynamicTextWorkspace,
  HyperFramesWorkspace,
  MotionHyperFramesWorkspace,
  MotionStudio,
  ProjectDossierPanel,
  QuizVideoWorkspace,
  VectorizeWorkspace,
  VideoCapture,
  VideoComparisonBuilder,
  VisualVariationStudio,
  VoicePolishPanel,
} from "./studio-shell-modules";

type Props = {
  tool: StudioTool;
  route: StudioRoute;
  projects: ContentProductionProject[];
  activeProjectId: string;
  activeProject: ContentProductionProject | undefined;
  onNavigate: (patch: Partial<StudioRoute>, replace?: boolean) => void;
  onNavigateCapcutMedia: (draftId: string, capcutMediaId: string) => void;
  onLinkDraft: (
    draftId: string,
    label: string,
    relation: CapCutDraftLink["relation"],
    explicitProjectId?: string,
    explicitStudioTitle?: string,
  ) => Promise<void>;
  onReplaceCapcutDraft: (
    previousDraftId: string,
    nextDraftId: string,
    label: string,
    projectPath?: string,
  ) => Promise<void>;
  onCreateStudioProject?: (initialTitle?: string) => void;
  projectSelectionControlled?: boolean;
  onAudacityLinkChanged: AudioPipelineWorkspaceProps["onAudacityLinkChanged"];
  onMediaChanged: (media: ContentMediaRecord[]) => Promise<void>;
};

type RequiredProps = {
  projects: ContentProductionProject[];
  onCreateProject: () => void;
};

function assertHandledTool(tool: never): never {
  throw new Error(`Workspace Studio non déclaré : ${String(tool)}`);
}

export function StudioProjectRequired({
  projects,
  onCreateProject,
}: RequiredProps) {
  return (
    <section
      className="studio-empty tools-project-required"
      role="status"
      aria-live="polite"
    >
      <span className="tools-project-required-icon" aria-hidden="true">
        !
      </span>
      <div className="tools-project-required-copy">
        <span className="tools-project-required-kicker">ACCÈS À L’OUTIL</span>
        <strong>Un projet Studio lié à CapCut est obligatoire</strong>
        <span>
          Choisis un brouillon CapCut existant disponible, ou crée un brouillon
          CapCut vide. Aucun outil ne fonctionne en dehors d’un projet rattaché.
        </span>
        {projects.some(
          (project) => !project.archivedAt && !project.capcutDrafts.length,
        ) ? (
          <small>
            Un ancien dossier sans liaison a été détecté : il doit être remplacé
            par un projet correctement lié.
          </small>
        ) : null}
      </div>
      <button type="button" onClick={onCreateProject}>
        Créer ou lier un dossier <span aria-hidden="true">→</span>
      </button>
    </section>
  );
}

export default function StudioToolWorkspace({
  tool,
  route,
  projects,
  activeProjectId,
  activeProject,
  onNavigate,
  onNavigateCapcutMedia,
  onLinkDraft,
  onReplaceCapcutDraft,
  onCreateStudioProject,
  projectSelectionControlled = false,
  onAudacityLinkChanged,
  onMediaChanged,
}: Props) {
  const currentLinkedDraftId =
    activeProject?.capcutDrafts?.[0]?.draftId ||
    activeProject?.comparison?.capcutDraftId ||
    "";
  // Cibles du miroir : médias classés réutilisés ou hybrides (classification v4).
  const reusedMediaIds = (activeProject?.media || [])
    .filter(
      (media) =>
        mediaOriginSummary(media) === "reused" ||
        mediaOriginSummary(media) === "hybrid",
    )
    .map((media) => media.mediaId);
  switch (tool) {
    case "speech":
      return (
        <CapCutSpeechStudio
          embedded
          studioProjectId={route.projectId}
          studioProjectTitle={
            projects.find((project) => project.projectId === route.projectId)
              ?.title || ""
          }
          linkedDrafts={
            projects.find((project) => project.projectId === route.projectId)
              ?.capcutDrafts || []
          }
          studioComparisonDraftId={
            projects.find((project) => project.projectId === route.projectId)
              ?.comparison?.capcutDraftId || ""
          }
          initialCapcutDraftId={currentLinkedDraftId}
          lockToLinkedDraft
          initialCapcutMediaId={route.capcutMediaId}
          onNavigate={onNavigate}
          onLinkDraft={onLinkDraft}
          onReplaceCapcutDraft={onReplaceCapcutDraft}
        />
      );
    case "captures":
      return (
        <VideoCapture
          key={`captures:${activeProjectId}`}
          projectId={activeProjectId}
          linkedDraftId={currentLinkedDraftId}
          initialCapcutMediaId={route.capcutMediaId}
          onNavigateCapcutMedia={onNavigateCapcutMedia}
          embedded
        />
      );
    case "voice":
      return (
        <VoicePolishPanel
          key={`voice:${activeProjectId}`}
          embedded
          studioProjectId={activeProjectId}
          studioProjectTitle={activeProject?.title || ""}
          linkedCapcutDraftId={currentLinkedDraftId}
          onReplaceCapcutDraft={onReplaceCapcutDraft}
          onOpenAudioCockpit={() =>
            onNavigate({ environment: "tools", tool: "audio" })
          }
        />
      );
    case "audio":
      return (
        <AudioPipelineWorkspace
          key={`audio:${activeProjectId}`}
          studioProjectId={activeProjectId}
          studioProjectTitle={activeProject?.title || ""}
          linkedCapcutDraftId={currentLinkedDraftId}
          audacityLink={
            activeProject?.audacityLink
              ? {
                  projectPath: activeProject.audacityLink.projectPath,
                  title: activeProject.audacityLink.title,
                  fingerprint: activeProject.audacityLink.fingerprint,
                  appVersion: activeProject.audacityLink.appVersion,
                  selectedTrackId: activeProject.audacityLink.selectedTrackId,
                  selectedTrackName:
                    activeProject.audacityLink.selectedTrackName,
                  watcherEnabled: activeProject.audacityLink.watcherEnabled,
                }
              : null
          }
          onAudacityLinkChanged={onAudacityLinkChanged}
        />
      );
    case "capcut":
      return (
        <CapCutControlRoom
          embedded
          projectId={activeProjectId}
          linkedDraftId={currentLinkedDraftId}
        />
      );
    case "reuse":
      return (
        <CapCutReuseStudio
          key={`reuse:${activeProjectId || "global"}:${currentLinkedDraftId}`}
          embedded
          projectId={activeProjectId}
          initialDraftId={currentLinkedDraftId}
          linkedDraftId={currentLinkedDraftId}
          lockedDraftId={currentLinkedDraftId}
        />
      );
    case "comparison":
      return (
        <VideoComparisonBuilder
          key={`comparison:${activeProjectId}`}
          embedded
          projectId={activeProjectId}
          onCreateStudioProject={onCreateStudioProject}
        />
      );
    case "dynamic-text":
      return (
        <DynamicTextWorkspace
          key={"dynamic-text:" + activeProjectId}
          projectId={activeProjectId}
          linkedDraftId={currentLinkedDraftId}
        />
      );
    case "quiz-video":
      return (
        <QuizVideoWorkspace
          key={"quiz-video:" + activeProjectId}
          projectId={activeProjectId}
          linkedDraftId={currentLinkedDraftId}
        />
      );
    case "motion":
      return (
        <MotionStudio
          key={`motion:${activeProjectId}`}
          embedded
          projectId={activeProjectId}
          linkedDraftId={currentLinkedDraftId}
        />
      );
    case "motion-hyperframes":
      return (
        <MotionHyperFramesWorkspace
          key={`motion-hyperframes:${activeProjectId || "global"}`}
          projectId={activeProjectId}
          linkedDraftId={currentLinkedDraftId}
        />
      );
    case "frame-animation":
      return (
        <CapCutFrameAnimationStudio
          key={`frame-animation:${activeProjectId || "global"}:${currentLinkedDraftId}`}
          embedded
          studioProjectId={activeProjectId}
          studioProjectTitle={activeProject?.title || ""}
          linkedDrafts={activeProject?.capcutDrafts || []}
          studioComparisonDraftId={
            activeProject?.comparison?.capcutDraftId || ""
          }
          initialCapcutDraftId={currentLinkedDraftId}
          initialCapcutMediaId={route.capcutMediaId}
          lockedDraftId={currentLinkedDraftId}
          onNavigate={onNavigate}
          onLinkDraft={onLinkDraft}
          onReplaceCapcutDraft={onReplaceCapcutDraft}
        />
      );
    case "visual-variation":
      return (
        <VisualVariationStudio
          key={`visual-variation:${activeProjectId || "global"}:${currentLinkedDraftId}`}
          embedded
          studioProjectId={activeProjectId}
          studioProjectTitle={activeProject?.title || ""}
          linkedDrafts={activeProject?.capcutDrafts || []}
          studioComparisonDraftId={
            activeProject?.comparison?.capcutDraftId || ""
          }
          initialCapcutDraftId={currentLinkedDraftId}
          lockedDraftId={currentLinkedDraftId}
          classification={
            activeProject?.classificationSummary?.classification ||
            "unclassified"
          }
          reusedMediaIds={reusedMediaIds}
          onReplaceCapcutDraft={onReplaceCapcutDraft}
        />
      );
    case "compilation":
      return (
        <CapCutCompilationBuilder
          key={`compilation:${activeProjectId || "global"}:${currentLinkedDraftId}`}
          embedded
          studioProjectId={activeProjectId}
          studioProjectTitle={activeProject?.title || ""}
          linkedDrafts={activeProject?.capcutDrafts || []}
          initialCapcutDraftId={currentLinkedDraftId}
          lockedDraftId={currentLinkedDraftId}
          onNavigate={onNavigate}
        />
      );
    case "hyperframes":
      return (
        <HyperFramesWorkspace
          key={`hyperframes:${activeProjectId || "global"}`}
          projectId={activeProjectId}
          projectTitle={activeProject?.title || "Dossier vidéo actif"}
          linkedDraftId={currentLinkedDraftId}
        />
      );
    case "vectorize":
      return (
        <VectorizeWorkspace
          key={`vectorize:${activeProjectId || "global"}`}
          projectId={activeProjectId}
          projectTitle={activeProject?.title || "Dossier vidéo actif"}
          linkedDraftId={currentLinkedDraftId}
        />
      );
    case "scripts":
      return (
        <AgentScriptManager
          key={`scripts:${activeProjectId}`}
          projectId={activeProjectId}
          productionIntent={activeProject?.productionIntent}
          format={activeProject?.format || ""}
          channel={activeProject?.publicationChannel || ""}
          referenceUrl={activeProject?.referenceUrl || ""}
          media={activeProject?.media || []}
        />
      );
    case "dossiers":
      return <ProjectDossierPanel projectId={activeProjectId} projectSelectionControlled={projectSelectionControlled} />;
    case "media":
      return (
        <ContentMediaClassifier
          key={`media:${activeProjectId}:${currentLinkedDraftId}`}
          projectId={activeProjectId}
          projectTitle={activeProject?.title || ""}
          linkedDraftId={currentLinkedDraftId}
          media={activeProject?.media || []}
          onMediaChanged={onMediaChanged}
        />
      );
    default:
      return assertHandledTool(tool);
  }
}
