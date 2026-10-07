"use client";

import { useMemo, useState } from "react";
import { readableErrorMessage } from "../domain/errors";
import type { ToolArtifact } from "../domain/tools-workspace";
import { useToolsArtifactsQuery } from "../store/api";
import ToolsQueryError from "./tools-query-error";

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

const ARTIFACT_LABELS: Record<ToolArtifact["toolId"], string> = {
  speech: "Paroles",
  captures: "Captures",
  voice: "Voix",
  audio: "Pipeline audio",
  capcut: "CapCut",
  reuse: "Réutilisation",
  comparison: "Comparaison",
  motion: "Motion",
  "dynamic-text": "Texte dynamique",
  "quiz-video": "Quiz vidéo",
  compilation: "Compilation",
  "frame-animation": "Animation captures",
  "visual-variation": "Variations visuelles",
  hyperframes: "HyperFrames",
  "motion-hyperframes": "Motion HyperFrames",
  vectorize: "Vectoriser",
  scripts: "Scripts agents",
  dossiers: "Dossiers et prompts",
  media: "Classification des médias",
};

function artifactLabel(toolId: ToolArtifact["toolId"]): string {
  return ARTIFACT_LABELS[toolId];
}

function artifactDownloadUrl(artifact: ToolArtifact): string {
  if (isRecord(artifact.data) && typeof artifact.data.downloadUrl === "string") return artifact.data.downloadUrl;
  if (typeof artifact.data === "string" && (artifact.data.startsWith("data:") || artifact.data.startsWith("blob:"))) return artifact.data;
  const body = artifact.kind === "text" || artifact.kind === "subtitle"
    ? String(artifact.data ?? "")
    : JSON.stringify(artifact.data, null, 2);
  const mime = artifact.kind === "text" || artifact.kind === "subtitle" ? artifact.mimeType || "text/plain" : "application/json";
  return "data:" + mime + ";charset=utf-8," + encodeURIComponent(body);
}

function previewData(artifact: ToolArtifact): { image?: string; text?: string; video?: string; audio?: string } {
  if (typeof artifact.data === "string") {
    if (artifact.data.startsWith("data:image/")) return { image: artifact.data };
    if (artifact.data.startsWith("data:audio/")) return { audio: artifact.data };
    return artifact.kind === "text" || artifact.kind === "subtitle" ? { text: artifact.data } : {};
  }
  if (!isRecord(artifact.data)) return {};
  if (typeof artifact.data.audioUrl === "string") return { audio: artifact.data.audioUrl };
  if (typeof artifact.data.previewUrl === "string") return { video: artifact.data.previewUrl };
  const sheets = Array.isArray(artifact.data.sheets) ? artifact.data.sheets : [];
  const firstSheet = sheets.find(isRecord);
  const dataUrl = firstSheet && typeof firstSheet.dataUrl === "string" ? firstSheet.dataUrl : "";
  return dataUrl.startsWith("data:image/") ? { image: dataUrl } : {};
}

export default function ToolsResultCenter({ projectId }: { projectId: string }) {
  const {
    currentData: artifacts,
    error,
    isError,
    isFetching,
    isLoading,
    refetch,
  } = useToolsArtifactsQuery({ projectId }, { pollingInterval: 2500, refetchOnFocus: true, refetchOnReconnect: true, skip: !projectId });
  const [copiedId, setCopiedId] = useState("");
  const visibleArtifacts = useMemo(() => (artifacts || [])
    .filter((artifact) => !artifact.review
      && artifact.metadata.reviewStatus === undefined
      && artifact.metadata.action !== "voice-audition"
      && artifact.metadata.action !== "voice-review-decision")
    .slice(0, 8), [artifacts]);

  async function copyPrompt(artifact: ToolArtifact) {
    if (!artifact.prompt) return;
    try {
      await navigator.clipboard.writeText(artifact.prompt);
      setCopiedId(artifact.artifactId);
      window.setTimeout(() => setCopiedId(""), 1800);
    } catch {
      // The prompt remains downloadable when clipboard permissions are unavailable.
    }
  }

  return (
    <section className="tools-dashboard-panel tools-result-center" aria-labelledby="tools-results-title">
      <div className="tools-dashboard-panel-heading">
        <div>
          <span className="tools-dashboard-panel-kicker">RÉSULTATS RÉCUPÉRABLES</span>
          <h2 id="tools-results-title">Derniers résultats</h2>
        </div>
        <button type="button" className="tools-dashboard-quiet-button" onClick={() => void refetch()} disabled={isFetching}>Actualiser</button>
      </div>
      {isError ? <ToolsQueryError
        title={artifacts ? "Actualisation impossible" : "Registre des résultats indisponible"}
        message={artifacts
          ? `Les résultats précédemment chargés restent affichés. ${readableErrorMessage(error, "Le registre local n’a pas répondu.")}`
          : readableErrorMessage(error, "Le registre local des résultats est indisponible.")}
        isRetrying={isFetching}
        onRetry={() => void refetch()}
      /> : null}
      {visibleArtifacts.length ? (
        <div className="tools-result-list">
          {visibleArtifacts.map((artifact) => {
            const preview = previewData(artifact);
            return (
              <article className="tools-result-card" key={artifact.artifactId}>
                <div className="tools-result-card-heading">
                  <div><span>{artifactLabel(artifact.toolId)} · {artifact.kind}</span><strong title={artifact.name}>{artifact.name}</strong></div>
                  <time dateTime={artifact.updatedAt}>{new Date(artifact.updatedAt).toLocaleDateString("fr-FR")}</time>
                </div>
                {preview.image ? <a href={preview.image} target="_blank" rel="noreferrer" className="tools-result-preview">
                  {/* These previews are locally generated data URLs; next/image cannot optimize arbitrary data URLs. */}
                  {/* eslint-disable-next-line @next/next/no-img-element */}
                  <img src={preview.image} alt={"Aperçu de " + artifact.name} />
                </a> : null}
                {preview.video ? <video className="tools-result-video" controls preload="metadata" src={preview.video}><track kind="captions" srcLang="fr" label="Sous-titres indisponibles" src="data:text/vtt,WEBVTT%0A" /></video> : null}
                {preview.audio ? <audio className="tools-result-audio" controls preload="metadata" src={preview.audio}><track kind="captions" srcLang="fr" label="Sous-titres indisponibles" src="data:text/vtt,WEBVTT%0A" />Votre navigateur ne peut pas lire ce fichier audio.</audio> : null}
                {preview.text ? <pre className="tools-result-text">{preview.text.slice(0, 420)}{preview.text.length > 420 ? "…" : ""}</pre> : null}
                <div className="tools-result-meta">
                  {artifact.metadata.sourceName ? <span>{String(artifact.metadata.sourceName)}</span> : null}
                  {artifact.metadata.captureCount ? <span>{String(artifact.metadata.captureCount)} captures</span> : null}
                  {artifact.prompt ? <button type="button" onClick={() => void copyPrompt(artifact)}>{copiedId === artifact.artifactId ? "Prompt copié" : "Copier le prompt"}</button> : null}
                  <a href={artifactDownloadUrl(artifact)} download={artifact.name.includes(".") || artifact.kind === "video" ? artifact.name : artifact.name + "." + (artifact.kind === "text" ? "txt" : artifact.kind === "subtitle" ? "srt" : "json")}>Télécharger</a>
                </div>
              </article>
            );
          })}
        </div>
      ) : (
        artifacts !== undefined ? (
          <div className="tools-result-empty" role="status">
            <strong>{artifacts.length ? "Les résultats en attente sont dans l’espace de validation" : "Aucun résultat enregistré"}</strong>
            <span>{artifacts.length ? "Ouvrez « À écouter et valider » pour écouter les propositions de l’agent et enregistrer votre décision." : "Chaque outil peut être utilisé seul. Ses résultats apparaîtront ici après la première opération."}</span>
          </div>
        ) : isError ? null : (
          <div className="tools-result-empty" role="status">
            <strong>{isLoading || isFetching ? "Chargement des résultats" : "Résultats en attente"}</strong>
            <span>Les résultats du projet actif apparaîtront ici après la lecture du registre local.</span>
          </div>
        )
      )}
      {(artifacts?.length || 0) > visibleArtifacts.length ? <p className="tools-result-more">+ {(artifacts?.length || 0) - visibleArtifacts.length} autres résultats dans ce dossier.</p> : null}
    </section>
  );
}
