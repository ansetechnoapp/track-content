"use client";

import { useScopedToolRun } from "../features/studio/use-tools-owner-scope";

import { useEffect, useMemo, useState } from "react";
import {
  createQuizVideoDraft,
  getQuizVideoTemplate,
  normalizeQuizVideoDraft,
  quizVideoManifest,
  quizVideoPrompt,
  QUIZ_VIDEO_DEFAULT_DURATION_SECONDS,
  QUIZ_VIDEO_FPS,
  QUIZ_VIDEO_KEYFRAMES,
  QUIZ_VIDEO_COUNTRIES,
  QUIZ_VIDEO_TEMPLATES,
  getQuizVideoCountry,
  runQuizVideoPreflight,
  switchQuizVideoCountry,
  switchQuizVideoTemplate,
  type QuizVideoDraft,
} from "../domain/quiz-video";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import { useCreateToolsArtifactMutation, useRenderQuizVideoMutation } from "../store/api";
import { quizVideoSnapshotChanged, quizVideoSnapshotHydrateRequested, selectQuizVideoHydrated, selectQuizVideoSnapshot } from "../store/quiz-slice";
import { toolRunUpserted } from "../store/tools-slice";
import { failureMessage } from "../features/production/failure-message";
import HyperFramesInlinePreview from "./hyperframes-inline-preview";
import { buildQuizVideoHyperFramesComponent } from "../domain/quiz-video-hyperframes/component";
import { quizVideoTiming } from "../domain/quiz-video-hyperframes/timing";
import type { HyperFramesRender } from "../store/api";

type Props = {
  projectId: string;
  linkedDraftId?: string;
};

const EMPTY_DRAFT = createQuizVideoDraft();
const HYPERFRAMES_STYLES = "/demos/motion-hyperframes/tailwind.css";
const HYPERFRAMES_GSAP = "/demos/motion-hyperframes/gsap.min.js";

async function waitForHyperFramesRender(jobId: string): Promise<HyperFramesRender> {
  const deadline = Date.now() + 15 * 60 * 1000;
  while (Date.now() < deadline) {
    const response = await fetch("/api/hyperframes/render/" + encodeURIComponent(jobId), { cache: "no-store" });
    const payload = await response.json().catch(() => null) as { render?: HyperFramesRender; error?: string } | null;
    if (!response.ok || !payload?.render) throw new Error(payload?.error || "Le statut HyperFrames est indisponible.");
    if (payload.render.status === "completed" || payload.render.status === "failed") return payload.render;
    await new Promise((resolve) => window.setTimeout(resolve, 1800));
  }
  throw new Error("Le rendu HyperFrames dépasse le délai de 15 minutes.");
}

function downloadText(text: string, name: string, mimeType: string): void {
  const blob = new Blob([text], { type: mimeType + ";charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = name;
  anchor.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export default function QuizVideoWorkspace({ projectId, linkedDraftId = "" }: Props) {
  const createScopedToolRun = useScopedToolRun();

  const dispatch = useAppDispatch();
  const snapshot = useAppSelector((state) => selectQuizVideoSnapshot(state, projectId));
  const hydrated = useAppSelector((state) => selectQuizVideoHydrated(state, projectId));
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const [renderQuizVideo] = useRenderQuizVideoMutation();
  const [notice, setNotice] = useState("Préparation du quiz…");
  const [rendering, setRendering] = useState(false);
  const draft = snapshot?.draft || EMPTY_DRAFT;
  const template = getQuizVideoTemplate(draft.templateId);
  const preflight = useMemo(() => runQuizVideoPreflight(draft), [draft]);
  const previewHtml = useMemo(() => buildQuizVideoHyperFramesComponent({
    draft, template, width: 1080, height: 1920, fps: QUIZ_VIDEO_FPS,
    stylesheetHref: HYPERFRAMES_STYLES, gsapHref: HYPERFRAMES_GSAP,
  }), [draft, template]);
  const previewDuration = quizVideoTiming(draft.durationSeconds, QUIZ_VIDEO_FPS).duration;

  useEffect(() => {
    if (projectId) dispatch(quizVideoSnapshotHydrateRequested({ projectId }));
  }, [dispatch, projectId]);

  function update(next: QuizVideoDraft, message?: string) {
    if (!projectId || !hydrated) return;
    dispatch(quizVideoSnapshotChanged({ projectId, snapshot: { version: 1, draft: normalizeQuizVideoDraft({ ...next, updatedAt: new Date().toISOString() }) } }));
    if (message) setNotice(message);
  }

  function updateField(field: keyof QuizVideoDraft, value: string) {
    update({ ...draft, [field]: value } as QuizVideoDraft);
  }

  function updateOption(index: number, value: string) {
    const options = draft.options.slice();
    options[index] = value;
    update({ ...draft, options });
  }

  function selectTemplate(templateId: string) {
    const next = switchQuizVideoTemplate(draft, templateId);
    update(next, `Variante « ${getQuizVideoTemplate(templateId).name} » appliquée`);
  }

  function exportManifest() {
    const manifest = quizVideoManifest(draft);
    downloadText(JSON.stringify(manifest, null, 2), "quiz-drapeaux-afrique-manifest.json", "application/json");
    void createToolsArtifact({ projectId, toolId: "quiz-video", kind: "json", name: "quiz-drapeaux-afrique-manifest.json", mimeType: "application/json", data: manifest, metadata: { templateId: draft.templateId, durationSeconds: draft.durationSeconds, keyframeCount: QUIZ_VIDEO_KEYFRAMES.length } }).unwrap().then(() => setNotice("Manifeste exporté et enregistré dans les résultats"), (error) => setNotice("JSON téléchargé, mais non enregistré : " + failureMessage(error, "erreur inconnue")));
  }

  async function render(quality: "preview" | "final") {
    if (!projectId) return setNotice("Sélectionnez d’abord un projet Studio actif");
    if (!preflight.ready) return setNotice("Rendu bloqué · " + preflight.blockers[0]);
    const operation = createScopedToolRun("quiz-video", { projectId, draftId: linkedDraftId }, [draft.templateId, draft.question, ...draft.options], { action: "render-quiz-video", quality, durationSeconds: draft.durationSeconds, keyframeCount: QUIZ_VIDEO_KEYFRAMES.length });
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    setRendering(true);
    setNotice("Rendu quiz HyperFrames " + (quality === "preview" ? "540p" : "1080p") + " local en cours…");
    try {
      const queued = await renderQuizVideo({ projectId, quality, draft, template }).unwrap();
      const result = await waitForHyperFramesRender(queued.jobId);
      if (result.status !== "completed" || !result.output) throw new Error(result.error || "Le rendu HyperFrames n’a pas abouti.");
      const fileUrl = "/api/hyperframes/render/" + encodeURIComponent(result.jobId) + "/file?format=mp4";
      const artifact = await createToolsArtifact({
        projectId,
        toolId: "quiz-video",
        kind: "video",
        name: result.output.fileName,
        mimeType: "video/mp4",
        data: { downloadUrl: fileUrl, previewUrl: fileUrl, renderId: result.jobId, quality },
        prompt: quizVideoPrompt(draft, template),
        metadata: { templateId: draft.templateId, subject: template.subject, format: "9:16", width: quality === "preview" ? 540 : 1080, height: quality === "preview" ? 960 : 1920, fps: QUIZ_VIDEO_FPS, durationSeconds: draft.durationSeconds, keyframeCount: QUIZ_VIDEO_KEYFRAMES.length, quality },
        artifactId: operation.operationId + "-video",
      }).unwrap();
      dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { persisted: true, renderId: result.jobId }, updatedAt: new Date().toISOString() }));
      setNotice("MP4 " + (quality === "preview" ? "540p" : "1080p") + " terminé · prêt à télécharger");
    } catch (error) {
      const message = failureMessage(error, "Rendu du quiz impossible");
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, updatedAt: new Date().toISOString() }));
      setNotice(message);
    } finally {
      setRendering(false);
    }
  }

  const ready = hydrated;
  return <section className="quiz-video-workspace" aria-label="Créateur de quiz vidéo">
    <header className="quiz-video-header">
      <div>
        <span className="quiz-video-eyebrow">QUIZ VIDÉO · SUJET SPÉCIFIQUE · LOCAL · 0 €</span>
        <h1>Un quiz qui a sa propre grammaire visuelle.</h1>
      <p>Premier template ciblé : drapeaux d’Afrique. La vidéo suit une seule question, un indice sans réponse, un temps de réflexion et une correction différée.</p>
      </div>
      <div className="quiz-video-header-badge"><strong>9</strong><span>étapes clés</span><small>{draft.durationSeconds} s · 9:16 · 30 fps</small></div>
    </header>
    <div className="quiz-video-grid">
      <section className="quiz-video-panel quiz-video-source">
        <div className="quiz-video-panel-heading"><span>01 · QUESTION</span><strong>Construire le quiz</strong></div>
        <div className="quiz-video-country-picker"><span>Pays cible · le drapeau et les textes se remplacent ensemble</span><div>{QUIZ_VIDEO_COUNTRIES.map((country) => <button type="button" key={country.id} className={draft.countryId === country.id ? "selected" : ""} disabled={!ready} onClick={() => update(switchQuizVideoCountry(draft, country.id), `Pays « ${getQuizVideoCountry(country.id).name} » appliqué`)} aria-pressed={draft.countryId === country.id}>{country.name}</button>)}</div></div>
        <label className="quiz-video-field">Titre du résultat<input disabled={!ready} value={draft.title} onChange={(event) => updateField("title", event.target.value)} /></label>
        <label className="quiz-video-field">Question<textarea disabled={!ready} rows={3} value={draft.question} onChange={(event) => updateField("question", event.target.value)} /></label>
        <div className="quiz-video-options"><span>Réponses · cliquer sur la bonne</span>{draft.options.slice(0, 3).map((option, index) => <div className="quiz-video-option-row" key={index}><button type="button" className={draft.correctIndex === index ? "selected" : ""} onClick={() => update({ ...draft, correctIndex: index }, `Réponse correcte : ${option}`)} aria-label={`Définir ${option} comme réponse correcte`} aria-pressed={draft.correctIndex === index}>{String.fromCharCode(65 + index)}</button><input disabled={!ready} value={option} onChange={(event) => updateOption(index, event.target.value)} /></div>)}</div>
        <label className="quiz-video-field">Explication de la réponse<textarea disabled={!ready} rows={4} value={draft.explanation} onChange={(event) => updateField("explanation", event.target.value)} /></label>
        <div className="quiz-video-field-row"><label className="quiz-video-field">Durée<input type="number" min={5} max={15} value={draft.durationSeconds} disabled={!ready} onChange={(event) => update({ ...draft, durationSeconds: Number(event.target.value) || QUIZ_VIDEO_DEFAULT_DURATION_SECONDS })} /></label><span className="quiz-video-duration-note">5 s = 9 étapes compressées<br />9 s recommandé · choix maintenus</span></div>
      </section>
      <section className="quiz-video-panel quiz-video-templates">
        <div className="quiz-video-panel-heading"><span>02 · VARIANTES</span><strong>Une animation par intention</strong></div>
        <div className="quiz-video-template-list">{QUIZ_VIDEO_TEMPLATES.map((item) => <button type="button" key={item.id} className={`quiz-video-template-card ${item.id === draft.templateId ? "selected" : ""}`} disabled={!ready} onClick={() => selectTemplate(item.id)}><span className={`quiz-video-swatch quiz-video-swatch-${item.animationVariant}`} style={{ background: `linear-gradient(135deg, ${item.backgroundColor}, ${item.accentColor})` }} /><strong>{item.name}</strong><small>{item.description}</small><em>{item.tags.join(" · ")}</em></button>)}</div>
        <div className="quiz-video-future-subjects"><span>EXTENSIONS PRÉVUES</span><strong>Sciences · Histoire · Sport</strong><small>Chaque sujet aura ses propres motifs, transitions, densité de texte et cadence.</small></div>
      </section>
      <section className="quiz-video-panel quiz-video-preview">
        <div className="quiz-video-panel-heading"><span>03 · APERÇU</span><strong>{template.name}</strong></div>
        <HyperFramesInlinePreview html={previewHtml} compositionId="quiz-video" title={"Aperçu HyperFrames · " + template.name} width={1080} height={1920} duration={previewDuration} />
        <p className="quiz-video-preview-note">Le rendu montre la hiérarchie validée : question unique, indice sans réponse, choix neutres, attente, révélation et CTA. <a href="/demos/quiz-correction-visuelle-v1.html">Voir la maquette validée</a></p>
      </section>
      <section className="quiz-video-panel quiz-video-control">
        <div className="quiz-video-panel-heading"><span>04 · CONTRÔLE</span><strong>Préparer l’export</strong></div>
        <div className={`quiz-video-ready ${preflight.ready ? "is-ready" : "is-blocked"}`}><strong>{preflight.ready ? "Prêt pour export" : "À compléter"}</strong><span>{preflight.ready ? "3 choix · 1 réponse · révélation pédagogique" : preflight.blockers[0]}</span></div>
        <div className="quiz-video-check-list">{preflight.checks.map((check) => <div key={check.label} className={check.ok ? "is-ok" : "is-warning"}><i aria-hidden="true">{check.ok ? "✓" : "!"}</i><span><strong>{check.label}</strong><small>{check.detail}</small></span></div>)}</div>
        {preflight.warnings.map((warning) => <p className="quiz-video-warning" key={warning}>{warning}</p>)}
        <div className="quiz-video-keyframe-list"><strong>9 visuels clés</strong>{QUIZ_VIDEO_KEYFRAMES.map((keyframe) => <span key={keyframe.index}><b>{String(keyframe.index).padStart(2, "0")}</b>{keyframe.label}<small>{keyframe.timing}</small></span>)}</div>
      </section>
    </div>
    <section className="quiz-video-export">
      <div><span>05 · LIVRABLES</span><strong>Récupérer la vidéo depuis cette interface</strong><small>Le manifeste et le MP4 restent associés au projet actif ; les détails techniques restent internes au traitement.</small></div>
      <div className="quiz-video-export-actions"><button type="button" disabled={!ready} onClick={exportManifest}>Télécharger le manifeste</button><button type="button" disabled={rendering || !ready || !preflight.ready} onClick={() => void render("preview")}>Aperçu MP4</button><button type="button" className="primary" disabled={rendering || !ready || !preflight.ready} onClick={() => void render("final")}>{rendering ? "Rendu…" : "Rendre MP4 1080p"}</button></div>
      <span className="quiz-video-status" role="status">{!ready ? "Préparation du quiz…" : notice}</span>
    </section>
  </section>;
}
