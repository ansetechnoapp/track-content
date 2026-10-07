"use client";

import dynamic from "next/dynamic";

function StudioModuleLoading() {
  return <div className="studio-module-loading" role="status">Ouverture de cet environnement…</div>;
}

const loadContentThoughtTreeV3 = () => import("./content-thought-tree-v3");
const loadIdeaDraftsInbox = () => import("./idea-drafts-inbox");
const loadContentProductionStudio = () => import("./content-production-studio");
const loadDolaOperationsDeck = () => import("./dola-operations-deck");
const loadMotionStudio = () => import("./motion-studio");
const loadMotionHyperFramesWorkspace = () => import("./motion-hyperframes-workspace");
const loadDynamicTextWorkspace = () => import("./dynamic-text-workspace");
const loadQuizVideoWorkspace = () => import("./quiz-video-workspace");
const loadContentAtlasV4 = () => import("../v4/content-atlas-v4");
const loadVideoCapture = () => import("./video-capture");
const loadVoicePolishPanel = () => import("./voice-polish-panel");
const loadAudioPipelineWorkspace = () => import("./audio-pipeline-workspace");
const loadCapCutControlRoom = () => import("./capcut-control-room");
const loadCapCutReuseStudio = () => import("./capcut-reuse-studio");
const loadCapCutSpeechStudio = () => import("./capcut-speech-studio");
const loadVideoComparisonBuilder = () => import("./video-comparison-builder");
const loadCapCutFrameAnimationStudio = () => import("./capcut-frame-animation-studio");
const loadVisualVariationStudio = () => import("./visual-variation-studio");
const loadCapCutCompilationBuilder = () => import("./capcut-compilation-builder");
const loadHyperFramesWorkspace = () => import("./hyperframes-workspace");
const loadVectorizeWorkspace = () => import("./vectorize-workspace");
const loadAgentScriptManager = () => import("./agent-script-manager");
const loadProjectDossierPanel = () => import("./project-dossier-panel");
const loadContentMediaClassifier = () => import("./content-media-classifier");
const loadLocalResetPanel = () => import("./local-reset-panel");

export const ContentThoughtTreeV3 = dynamic(loadContentThoughtTreeV3, { ssr: false, loading: StudioModuleLoading });
export const IdeaDraftsInbox = dynamic(loadIdeaDraftsInbox, { ssr: false, loading: StudioModuleLoading });
export const ContentProductionStudio = dynamic(loadContentProductionStudio, { ssr: false, loading: StudioModuleLoading });
export const DolaOperationsDeck = dynamic(loadDolaOperationsDeck, { ssr: false, loading: StudioModuleLoading });
export const MotionStudio = dynamic(loadMotionStudio, { ssr: false, loading: StudioModuleLoading });
export const MotionHyperFramesWorkspace = dynamic(loadMotionHyperFramesWorkspace, { ssr: false, loading: StudioModuleLoading });
export const DynamicTextWorkspace = dynamic(loadDynamicTextWorkspace, { ssr: false, loading: StudioModuleLoading });
export const QuizVideoWorkspace = dynamic(loadQuizVideoWorkspace, { ssr: false, loading: StudioModuleLoading });
export const ContentAtlasV4 = dynamic(loadContentAtlasV4, { ssr: false, loading: StudioModuleLoading });
export const VideoCapture = dynamic(loadVideoCapture, { ssr: false, loading: StudioModuleLoading });
export const VoicePolishPanel = dynamic(loadVoicePolishPanel, { ssr: false, loading: StudioModuleLoading });
export const AudioPipelineWorkspace = dynamic(loadAudioPipelineWorkspace, { ssr: false, loading: StudioModuleLoading });
export const CapCutControlRoom = dynamic(loadCapCutControlRoom, { ssr: false, loading: StudioModuleLoading });
export const CapCutReuseStudio = dynamic(loadCapCutReuseStudio, { ssr: false, loading: StudioModuleLoading });
export const CapCutSpeechStudio = dynamic(loadCapCutSpeechStudio, { ssr: false, loading: StudioModuleLoading });
export const VideoComparisonBuilder = dynamic(loadVideoComparisonBuilder, { ssr: false, loading: StudioModuleLoading });
export const CapCutFrameAnimationStudio = dynamic(loadCapCutFrameAnimationStudio, { ssr: false, loading: StudioModuleLoading });
export const VisualVariationStudio = dynamic(loadVisualVariationStudio, { ssr: false, loading: StudioModuleLoading });
export const CapCutCompilationBuilder = dynamic(loadCapCutCompilationBuilder, { ssr: false, loading: StudioModuleLoading });
export const HyperFramesWorkspace = dynamic(loadHyperFramesWorkspace, { ssr: false, loading: StudioModuleLoading });
export const VectorizeWorkspace = dynamic(loadVectorizeWorkspace, { ssr: false, loading: StudioModuleLoading });
export const AgentScriptManager = dynamic(loadAgentScriptManager, { ssr: false, loading: StudioModuleLoading });
export const ProjectDossierPanel = dynamic(loadProjectDossierPanel, { ssr: false, loading: StudioModuleLoading });
export const ContentMediaClassifier = dynamic(loadContentMediaClassifier, { ssr: false, loading: StudioModuleLoading });
export const LocalResetPanel = dynamic(loadLocalResetPanel, { ssr: false, loading: StudioModuleLoading });
