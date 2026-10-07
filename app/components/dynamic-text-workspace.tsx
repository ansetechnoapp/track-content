"use client";

import { useScopedToolRun } from "../features/studio/use-tools-owner-scope";

import { useEffect, useMemo, useState } from "react";
import { buildDynamicTextSrt, createDynamicTextCues, createDynamicTextDraft, dynamicTextManifest, DYNAMIC_TEXT_FPS, DYNAMIC_TEXT_MAX_DURATION_SECONDS, DYNAMIC_TEXT_MIN_DURATION_SECONDS, DYNAMIC_TEXT_TEMPLATES, getDynamicTextTemplate, normalizeDynamicTextDraft, runDynamicTextPreflight, switchDynamicTextTemplate, updateDynamicTextDuration, type DynamicTextDraft } from "../domain/dynamic-text";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import { useCreateToolsArtifactMutation, useRenderDynamicTextMutation } from "../store/api";
import { dynamicTextSnapshotChanged, dynamicTextSnapshotHydrateRequested, selectDynamicTextHydrated, selectDynamicTextSnapshot } from "../store/dynamic-text-slice";
import { toolRunUpserted } from "../store/tools-slice";
import { failureMessage } from "../features/production/failure-message";
import HyperFramesInlinePreview from "./hyperframes-inline-preview";
import { buildDynamicTextHyperFramesComponent } from "../domain/dynamic-text-hyperframes/component";
import { dynamicTextDuration } from "../domain/dynamic-text-hyperframes/timing";
import type { HyperFramesRender } from "../store/api";

type Props = {
  projectId: string;
  linkedDraftId?: string;
};

const EMPTY_DYNAMIC_TEXT_DRAFT = createDynamicTextDraft();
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
  anchor.style.display = "none";
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export default function DynamicTextWorkspace({ projectId, linkedDraftId = "" }: Props) {
  const createScopedToolRun = useScopedToolRun();

  const dispatch = useAppDispatch();
  const storedSnapshot = useAppSelector((state) => selectDynamicTextSnapshot(state, projectId));
  const projectHydrated = useAppSelector((state) => selectDynamicTextHydrated(state, projectId));
  const [createToolsArtifact] = useCreateToolsArtifactMutation();
  const [renderDynamicText] = useRenderDynamicTextMutation();
  const [status, setStatus] = useState("Préparation du texte dynamique…");
  const [statusProjectId, setStatusProjectId] = useState("");
  const [rendering, setRendering] = useState(false);
  const [copied, setCopied] = useState("");
  const draft = storedSnapshot?.draft || EMPTY_DYNAMIC_TEXT_DRAFT;
  const template = getDynamicTextTemplate(draft.templateId);
  const preflight = useMemo(() => runDynamicTextPreflight(draft), [draft]);
  const previewHtml = useMemo(() => buildDynamicTextHyperFramesComponent({
    draft, template, width: 1080, height: 1920, fps: DYNAMIC_TEXT_FPS,
    stylesheetHref: HYPERFRAMES_STYLES, gsapHref: HYPERFRAMES_GSAP,
  }), [draft, template]);
  const previewDuration = dynamicTextDuration(draft, DYNAMIC_TEXT_FPS);

  useEffect(() => {
    if (!projectId) return;
    dispatch(dynamicTextSnapshotHydrateRequested({ projectId }));
  }, [dispatch, projectId]);

  function update(next: DynamicTextDraft, message?: string) {
    if (!projectId || !projectHydrated) return;
    dispatch(dynamicTextSnapshotChanged({ projectId, snapshot: { version: 1, draft: normalizeDynamicTextDraft({ ...next, updatedAt: new Date().toISOString() }) } }));
    if (message) setNotice(message);
  }

  function setNotice(message: string) {
    setStatusProjectId(projectId);
    setStatus(message);
  }

  function updateText(text: string) {
    const next = { ...draft, text: text.slice(0, 5000), cues: createDynamicTextCues(text, draft.durationSeconds) };
    update(next, next.cues.length + " mot(s) synchronisé(s) automatiquement");
  }

  function selectTemplate(templateId: string) {
    update(switchDynamicTextTemplate(draft, templateId), "Template « " + getDynamicTextTemplate(templateId).name + " » appliqué");
  }

  function exportSrt() {
    if (!preflight.ready) return setNotice("Export bloqué · " + preflight.blockers[0]);
    const srt = buildDynamicTextSrt(draft);
    downloadText(srt, draft.templateId + "-" + draft.durationSeconds + "s.srt", "application/x-subrip");
    void createToolsArtifact({
      projectId,
      toolId: "dynamic-text",
      kind: "subtitle",
      name: draft.templateId + "-" + draft.durationSeconds + "s.srt",
      mimeType: "application/x-subrip",
      data: srt,
      metadata: { templateId: draft.templateId, durationSeconds: draft.durationSeconds, wordCount: preflight.wordCount },
    }).unwrap().then(() => setNotice("SRT exporté et enregistré dans les résultats"), (error) => setNotice("SRT téléchargé, mais non enregistré : " + failureMessage(error, "erreur inconnue")));
  }

  function exportManifest() {
    const manifest = dynamicTextManifest(draft);
    const json = JSON.stringify(manifest, null, 2);
    downloadText(json, draft.templateId + "-" + draft.durationSeconds + "s-manifest.json", "application/json");
    void createToolsArtifact({
      projectId,
      toolId: "dynamic-text",
      kind: "json",
      name: draft.templateId + "-" + draft.durationSeconds + "s-manifest.json",
      mimeType: "application/json",
      data: manifest,
      metadata: { templateId: draft.templateId, durationSeconds: draft.durationSeconds, wordCount: preflight.wordCount },
    }).unwrap().then(() => setNotice("Manifeste JSON exporté et enregistré dans les résultats"), (error) => setNotice("JSON téléchargé, mais non enregistré : " + failureMessage(error, "erreur inconnue")));
  }

  async function copyValue(value: string, label: string) {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(label);
      setNotice(label + " copié");
      window.setTimeout(() => setCopied(""), 1800);
    } catch {
      setNotice("Copie indisponible · utilisez le téléchargement");
    }
  }

  async function render(quality: "preview" | "final") {
    if (!projectId) return setNotice("Sélectionnez d’abord un projet Studio actif");
    if (!preflight.ready) return setNotice("Rendu bloqué · " + preflight.blockers[0]);
    const operation = createScopedToolRun("dynamic-text", { projectId, draftId: linkedDraftId }, [draft.templateId, draft.text], { action: "render-dynamic-text", quality, durationSeconds: draft.durationSeconds, wordCount: preflight.wordCount });
    dispatch(toolRunUpserted({ ...operation, status: "running", updatedAt: new Date().toISOString() }));
    setRendering(true);
    setNotice("Rendu HyperFrames " + (quality === "preview" ? "540p" : "1080p") + " local en cours…");
    try {
      const queued = await renderDynamicText({ projectId, quality, draft, template }).unwrap();
      const result = await waitForHyperFramesRender(queued.jobId);
      if (result.status !== "completed" || !result.output) throw new Error(result.error || "Le rendu HyperFrames n’a pas abouti.");
      const fileUrl = "/api/hyperframes/render/" + encodeURIComponent(result.jobId) + "/file?format=mp4";
      const artifact = await createToolsArtifact({
        projectId,
        toolId: "dynamic-text",
        kind: "video",
        name: result.output.fileName,
        mimeType: "video/mp4",
        data: { downloadUrl: fileUrl, previewUrl: fileUrl, renderId: result.jobId, quality },
        metadata: { templateId: draft.templateId, format: "9:16", width: quality === "preview" ? 540 : 1080, height: quality === "preview" ? 960 : 1920, fps: DYNAMIC_TEXT_FPS, durationSeconds: draft.durationSeconds, wordCount: preflight.wordCount, quality },
        artifactId: operation.operationId + "-video",
      }).unwrap();
      dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { persisted: true, renderId: result.jobId }, updatedAt: new Date().toISOString() }));
      setNotice("MP4 " + (quality === "preview" ? "540p" : "1080p") + " terminé · prêt à télécharger");
    } catch (error) {
      const message = failureMessage(error, "Rendu du texte impossible");
      dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, updatedAt: new Date().toISOString() }));
      setNotice(message);
    } finally {
      setRendering(false);
    }
  }

  const manifestText = JSON.stringify(dynamicTextManifest(draft), null, 2);
  const srtText = buildDynamicTextSrt(draft);
  const ready = projectHydrated;
  const statusText = !projectHydrated
    ? "Préparation du texte dynamique…"
    : statusProjectId === projectId && status
      ? status
      : "Prêt · " + draft.cues.length + " mot(s) synchronisé(s)";
  return <section className="dynamic-text-workspace" aria-label="Texte dynamique">
    <header className="dynamic-text-header">
      <div>
        <span className="dynamic-text-eyebrow">TEXTE DYNAMIQUE · LOCAL · 0 €</span>
        <h1>Des textes animés réutilisables.</h1>
        <p>Écrivez une phrase, choisissez une recette et vérifiez le rendu avant de récupérer le MP4, le SRT et le manifeste.</p>
      </div>
      <div className="dynamic-text-header-badge"><strong>{DYNAMIC_TEXT_TEMPLATES.length}</strong><span>templates</span><small>9:16 · 30 fps</small></div>
    </header>
    <div className="dynamic-text-grid">
      <section className="dynamic-text-panel dynamic-text-source">
        <div className="dynamic-text-panel-heading"><span>01 · SOURCE</span><strong>Texte et rythme</strong></div>
        <label className="dynamic-text-field">Titre du résultat<input value={draft.title} disabled={!ready} onChange={(event) => update({ ...draft, title: event.target.value.slice(0, 160) })} /></label>
        <label className="dynamic-text-field">Texte à animer<textarea value={draft.text} disabled={!ready} onChange={(event) => updateText(event.target.value)} rows={8} placeholder="Écrivez votre phrase ou votre mini-script…" /></label>
        <div className="dynamic-text-field-row">
          <label className="dynamic-text-field">Durée (secondes)<input type="number" min={DYNAMIC_TEXT_MIN_DURATION_SECONDS} max={DYNAMIC_TEXT_MAX_DURATION_SECONDS} value={draft.durationSeconds} disabled={!ready} onChange={(event) => update(updateDynamicTextDuration(draft, Number(event.target.value) || DYNAMIC_TEXT_MIN_DURATION_SECONDS), "Durée recalculée · cues synchronisés")} /></label>
          <label className="dynamic-text-field dynamic-text-color-field">Accent<input type="color" value={draft.accentColor} disabled={!ready} onChange={(event) => update({ ...draft, accentColor: event.target.value })} /></label>
        </div>
        <label className="dynamic-text-check"><input type="checkbox" checked={draft.showProgress} disabled={!ready} onChange={(event) => update({ ...draft, showProgress: event.target.checked })} /> Afficher la barre de progression</label>
        <div className="dynamic-text-source-meta"><strong>{preflight.wordCount} mot(s)</strong><span>{draft.durationSeconds} s · un intervalle par mot</span></div>
      </section>
      <section className="dynamic-text-panel dynamic-text-templates">
        <div className="dynamic-text-panel-heading"><span>02 · RECETTES</span><strong>Choisir un template</strong></div>
        <div className="dynamic-text-template-list">{DYNAMIC_TEXT_TEMPLATES.map((item) => <button type="button" key={item.id} className={"dynamic-text-template-card " + (item.id === draft.templateId ? "selected" : "")} disabled={!ready} onClick={() => selectTemplate(item.id)}><span className="dynamic-text-template-swatch" style={{ background: "linear-gradient(135deg, " + item.backgroundColor + ", " + item.accentColor + ")" }} /><strong>{item.name}</strong><small>{item.description}</small><em>{item.useCase}</em><b>{item.capcutEditable ? "Paramètres compatibles CapCut" : "Effet HyperFrames · manifest requis"}</b></button>)}</div>
      </section>
      <section className="dynamic-text-panel dynamic-text-preview">
        <div className="dynamic-text-panel-heading"><span>03 · APERÇU</span><strong>{template.name}</strong></div>
        <HyperFramesInlinePreview html={previewHtml} compositionId="dynamic-text" title={"Aperçu HyperFrames · " + template.name} width={1080} height={1920} duration={previewDuration} />
        <p className="dynamic-text-preview-note">Le preview montre la position, le rythme, la zone sûre et l’effet actif du template.</p>
      </section>
      <section className="dynamic-text-panel dynamic-text-quality">
        <div className="dynamic-text-panel-heading"><span>04 · CONTRÔLE</span><strong>Avant export</strong></div>
        <div className={"dynamic-text-ready " + (preflight.ready ? "is-ready" : "is-blocked")}><strong>{preflight.ready ? "Prêt pour export" : "À compléter"}</strong><span>{preflight.ready ? template.safeZone + " · maximum " + template.maxLines + " ligne(s)" : preflight.blockers[0]}</span></div>
        <div className="dynamic-text-check-list">{preflight.checks.map((check) => <div key={check.label} className={check.ok ? "is-ok" : "is-warning"}><i aria-hidden="true">{check.ok ? "✓" : "!"}</i><span><strong>{check.label}</strong><small>{check.detail}</small></span></div>)}</div>
        {preflight.warnings.map((warning) => <p className="dynamic-text-warning" key={warning}>{warning}</p>)}
        <div className="dynamic-text-cue-preview" aria-label="Premiers mots synchronisés"><strong>Synchronisation</strong>{draft.cues.slice(0, 12).map((cue) => <span key={cue.id}>{cue.text}</span>)}{draft.cues.length > 12 ? <small>+ {draft.cues.length - 12} autres mots</small> : null}</div>
      </section>
    </div>
    <section className="dynamic-text-export">
      <div><span>05 · LIVRABLES</span><strong>Récupérer depuis cette interface</strong><small>Les exports sont enregistrés dans le centre de résultats du projet actif.</small></div>
      <div className="dynamic-text-export-actions">
        <button type="button" onClick={() => void copyValue(srtText, "SRT")} disabled={!ready || !preflight.ready}>{copied === "SRT" ? "SRT copié" : "Copier SRT"}</button>
        <button type="button" onClick={exportSrt} disabled={!ready || !preflight.ready}>Télécharger SRT</button>
        <button type="button" onClick={() => void copyValue(manifestText, "JSON")} disabled={!ready}>{copied === "JSON" ? "JSON copié" : "Copier JSON"}</button>
        <button type="button" onClick={exportManifest} disabled={!ready}>Télécharger JSON</button>
        <button type="button" onClick={() => void render("preview")} disabled={rendering || !ready || !preflight.ready}>Aperçu MP4</button>
        <button type="button" className="primary" onClick={() => void render("final")} disabled={rendering || !ready || !preflight.ready}>{rendering ? "Rendu…" : "Rendre MP4 1080p"}</button>
      </div>
      <span className="dynamic-text-status" role="status">{statusText}</span>
    </section>
  </section>;
}
