"use client";

import { useMemo } from "react";
import { readableErrorMessage } from "../domain/errors";
import { getReviewArtifactDownload } from "../domain/review-artifact-download";
import type { ToolArtifact, ToolArtifactReview } from "../domain/tools-workspace";
import { useCreateToolsArtifactMutation, useToolsArtifactsQuery } from "../store/api";
import ToolsQueryError from "./tools-query-error";

type ReviewChoice = {
  review: ToolArtifactReview;
  artifacts: ToolArtifact[];
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value) && typeof value === "object" && !Array.isArray(value);
}

function reviewOf(artifact: ToolArtifact): ToolArtifactReview | null {
  if (artifact.review) return artifact.review;
  const status = artifact.metadata.reviewStatus;
  const groupId = artifact.metadata.reviewGroupId;
  const choiceId = artifact.metadata.reviewChoiceId;
  if ((status !== "pending" && status !== "approved" && status !== "rejected")
    || typeof groupId !== "string" || typeof choiceId !== "string") return null;
  return { status, groupId, choiceId, requestedAt: artifact.createdAt };
}

function groupChoices(artifacts: ToolArtifact[], statuses: ToolArtifactReview["status"][]): ReviewChoice[] {
  const decisions = artifacts
    .filter((artifact) => artifact.metadata.action === "voice-review-decision")
    .sort((left, right) => Date.parse(right.createdAt) - Date.parse(left.createdAt));
  const decisionsByGroup = new Map<string, ToolArtifact[]>();
  for (const decision of decisions) {
    const groupId = String(decision.metadata.reviewGroupId || "");
    const current = decisionsByGroup.get(groupId) || [];
    current.push(decision);
    decisionsByGroup.set(groupId, current);
  }

  const groups = new Map<string, ReviewChoice>();
  for (const artifact of artifacts) {
    if (artifact.metadata.action === "voice-review-decision") continue;
    const review = reviewOf(artifact);
    if (!review) continue;
    const key = `${review.groupId}:${review.choiceId}`;
    const group = groups.get(key) || { review, artifacts: [] };
    group.artifacts.push(artifact);
    groups.set(key, group);
  }

  const choices = [...groups.values()].map((choice) => {
    const groupEvents = decisionsByGroup.get(choice.review.groupId) || [];
    const newestGroupDecision = groupEvents[0];
    const newestChoiceDecision = groupEvents.find((event) => event.metadata.reviewChoiceId === choice.review.choiceId);
    let status: ToolArtifactReview["status"] = "pending";
    let decidedAt: string | undefined;
    if (newestGroupDecision?.metadata.decision === "approved") {
      status = newestGroupDecision.metadata.reviewChoiceId === choice.review.choiceId ? "approved" : "rejected";
      decidedAt = newestGroupDecision.createdAt;
    } else if (newestChoiceDecision?.metadata.decision === "rejected") {
      status = "rejected";
      decidedAt = newestChoiceDecision.createdAt;
    }
    return {
      ...choice,
      review: { ...choice.review, status, ...(decidedAt ? { decidedAt } : {}) },
    };
  });
  return choices
    .filter((choice) => statuses.includes(choice.review.status))
    .sort((left, right) => Date.parse(right.review.decidedAt || right.review.requestedAt) - Date.parse(left.review.decidedAt || left.review.requestedAt));
}

function audioUrl(artifact: ToolArtifact): string | null {
  if (!isRecord(artifact.data)) return null;
  return typeof artifact.data.audioUrl === "string" ? artifact.data.audioUrl : null;
}

function choiceLabel(choice: ReviewChoice): string {
  const first = choice.artifacts[0];
  if (first?.metadata.action === "voice-narration") {
    const narrationLabel = first.metadata.sampleLabel || first.name;
    return typeof narrationLabel === "string" ? narrationLabel : "Narration complète";
  }
  const voice = choice.artifacts.find((artifact) => typeof artifact.metadata.voice === "string")?.metadata.voice;
  return typeof voice === "string" ? voice : first?.name || "Résultat de l’agent";
}

export default function ToolsReviewCenter({ projectId }: { projectId: string }) {
  const {
    currentData: artifacts,
    error,
    isError,
    isFetching,
    isLoading,
    refetch,
  } = useToolsArtifactsQuery({ projectId }, { pollingInterval: 2500, refetchOnFocus: true, refetchOnReconnect: true, skip: !projectId });
  const [createArtifact, reviewRequest] = useCreateToolsArtifactMutation();
  const pending = useMemo(() => groupChoices(artifacts || [], ["pending"]), [artifacts]);
  const decided = useMemo(() => groupChoices(artifacts || [], ["approved", "rejected"]).slice(0, 6), [artifacts]);

  async function decide(choice: ReviewChoice, decision: "approved" | "rejected") {
    try {
      await createArtifact({
        projectId,
        toolId: "voice",
        name: `Décision de validation · ${choiceLabel(choice)}`,
        kind: "json",
        mimeType: "application/json",
        artifactId: `voice-review-${crypto.randomUUID()}`,
        data: {
          schema_version: 1,
          reviewGroupId: choice.review.groupId,
          reviewChoiceId: choice.review.choiceId,
          decision,
          artifactIds: choice.artifacts.map((artifact) => artifact.artifactId),
        },
        metadata: {
          action: "voice-review-decision",
          reviewGroupId: choice.review.groupId,
          reviewChoiceId: choice.review.choiceId,
          decision,
        },
      }).unwrap();
    } catch {
      // The query error below stays visible; the agent must not infer a decision that was not saved.
    }
  }

  function renderChoice(choice: ReviewChoice, isPending: boolean) {
    const voice = choiceLabel(choice);
    const busy = reviewRequest.isLoading;
    return (
      <article className={`tools-review-choice ${choice.review.status === "approved" ? "is-approved" : choice.review.status === "rejected" ? "is-rejected" : "is-pending"}`} key={`${choice.review.groupId}:${choice.review.choiceId}`}>
        <div className="tools-review-choice-heading">
          <div><span>{isPending ? "L’agent attend votre choix" : choice.review.status === "approved" ? "Validé par vous" : "Écarté par vous"}</span><strong>{voice}</strong></div>
          {!isPending ? <time dateTime={choice.review.decidedAt}>{choice.review.decidedAt ? new Date(choice.review.decidedAt).toLocaleString("fr-FR") : "Décision enregistrée"}</time> : null}
        </div>
        <div className="tools-review-samples">
          {choice.artifacts.map((artifact) => {
            const src = audioUrl(artifact);
            const sample = typeof artifact.metadata.sampleLabel === "string" ? artifact.metadata.sampleLabel : artifact.name;
            const data = isRecord(artifact.data) ? artifact.data : null;
            const downloadUrl = typeof data?.downloadUrl === "string" ? data.downloadUrl : src;
            const downloadName = typeof data?.downloadName === "string" ? data.downloadName : artifact.name;
            const fallbackDownload = getReviewArtifactDownload(artifact.data, artifact.name);
            const subtitleUrl = typeof data?.subtitleDownloadUrl === "string" ? data.subtitleDownloadUrl : null;
            const subtitleName = typeof data?.subtitleDownloadName === "string" ? data.subtitleDownloadName : "narration.srt";
            const timingWarning = typeof data?.wordTimingWarning === "string"
              ? data.wordTimingWarning
              : typeof artifact.metadata.wordTimingWarning === "string" ? artifact.metadata.wordTimingWarning : null;
            return (
              <div className="tools-review-sample" key={artifact.artifactId}>
                <strong>{sample}</strong>
                {src ? <>
                  <audio controls preload="metadata" src={src}>Votre lecteur ne peut pas lire cet audio.</audio>
                  {timingWarning ? <small role="note">{timingWarning}</small> : null}
                  {downloadUrl ? <a href={downloadUrl} download={downloadName}>Télécharger l’audio</a> : null}
                  {subtitleUrl ? <a href={subtitleUrl} download={subtitleName}>Télécharger les timecodes SRT</a> : null}
                </> : (
                  fallbackDownload.kind === "link"
                    ? <a href={fallbackDownload.href} download={fallbackDownload.downloadName}>Ouvrir ou télécharger le résultat</a>
                    : <small className="tools-review-unavailable" role="status">{fallbackDownload.message}</small>
                )}
              </div>
            );
          })}
        </div>
        {isPending ? <div className="tools-review-actions">
          <button type="button" className="tools-review-approve" onClick={() => void decide(choice, "approved")} disabled={busy}>
            {busy ? "Enregistrement…" : choice.artifacts.some((artifact) => artifact.metadata.action === "voice-audition") ? "Je valide cette voix" : choice.artifacts.some((artifact) => artifact.metadata.action === "voice-narration") ? "Je valide cette narration" : "Je valide ce résultat"}
          </button>
          <button type="button" className="tools-review-reject" onClick={() => void decide(choice, "rejected")} disabled={busy}>Je ne retiens pas ce résultat</button>
        </div> : null}
      </article>
    );
  }

  return (
    <section className="tools-dashboard-panel tools-review-center" aria-labelledby="tools-review-title">
      <div className="tools-dashboard-panel-heading">
        <div>
          <span className="tools-dashboard-panel-kicker">ESPACE DE VALIDATION · DÉCISION PARTAGÉE AVEC L’AGENT</span>
          <h2 id="tools-review-title">À écouter et valider</h2>
        </div>
        <button type="button" className="tools-dashboard-quiet-button" onClick={() => void refetch()} disabled={isFetching || !projectId}>Actualiser</button>
      </div>
      <p className="tools-review-instructions">Quand un résultat apparaît ici comme en attente, l’agent attend votre décision depuis cet espace. Écoutez ou consultez le résultat, puis validez-le ou écartez-le. Le choix enregistré est partagé avec l’agent; tant qu’il n’est pas validé, aucune étape dépendante ne continue.</p>
      {isError ? <ToolsQueryError title="Espace de validation indisponible" message={readableErrorMessage(error, "Le registre local n’a pas répondu.")} isRetrying={isFetching} onRetry={() => void refetch()} /> : null}
      {pending.length ? <div className="tools-review-list">{pending.map((choice) => renderChoice(choice, true))}</div> : (
        <div className="tools-review-empty" role="status">
          <strong>{isLoading ? "Chargement des demandes de validation" : "Aucune validation en attente"}</strong>
          <span>Quand l’agent attend votre choix, la demande apparaît ici avec son résultat à écouter ou consulter.</span>
        </div>
      )}
      {reviewRequest.error ? <p className="tools-review-error" role="alert">La décision n’a pas été enregistrée. {readableErrorMessage(reviewRequest.error, "Le registre a refusé la mise à jour.")}</p> : null}
      {decided.length ? <details className="tools-review-history"><summary>Décisions enregistrées ({decided.length})</summary><div className="tools-review-list">{decided.map((choice) => renderChoice(choice, false))}</div></details> : null}
    </section>
  );
}
