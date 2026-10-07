"use client";

import { useAppDispatch, useAppSelector } from "../store/hooks";
import { themeChanged, themeHydrateRequested } from "../store/studio-slice";
import { capcutTemplatesChanged, compilationTemplatesChanged, frameAnimationTemplatesChanged, preferencesHydrateRequested, productionLibrariesChanged } from "../store/preferences-slice";
import { toolsHydrateRequested, toolsSnapshotRemoveRequested, toolsSnapshotWriteRequested, toolsStorageOwner } from "../store/tools-slice";
import { atlasCanvasChanged, atlasReset, atlasSnapshotHydrateRequested } from "../store/atlas-slice";
import { dynamicTextReset, dynamicTextSnapshotChanged, dynamicTextSnapshotHydrateRequested } from "../store/dynamic-text-slice";
import { motionReset, motionSnapshotChanged, motionSnapshotHydrateRequested } from "../store/motion-slice";
import { quizVideoReset, quizVideoSnapshotChanged, quizVideoSnapshotHydrateRequested } from "../store/quiz-slice";
import { getLocalPersistenceRetryAction, localPersistenceOperationLabel } from "./local-persistence-status-model";

export default function LocalPersistenceStatus({ ownerKey }: { ownerKey: string }) {
  const dispatch = useAppDispatch();
  const byKey = useAppSelector((state) => state.localPersistence.byKey);
  const theme = useAppSelector((state) => state.studio.theme);
  const customProductionNiches = useAppSelector((state) => state.preferences.customProductionNiches);
  const customProductionTypes = useAppSelector((state) => state.preferences.customProductionTypes);
  const capcutTemplates = useAppSelector((state) => state.preferences.capcutTemplates);
  const frameAnimationTemplates = useAppSelector((state) => state.preferences.frameAnimationTemplates);
  const compilationTemplates = useAppSelector((state) => state.preferences.compilationTemplates);
  const assets = useAppSelector((state) => state.tools.assets);
  const runs = useAppSelector((state) => state.tools.runs);
  const ownerGeneration = useAppSelector((state) => state.tools.ownerGeneration);
  const quizVideoByProjectId = useAppSelector((state) => state.quizVideo.byProjectId);
  const motionByProjectId = useAppSelector((state) => state.motion.byProjectId);
  const dynamicTextByProjectId = useAppSelector((state) => state.dynamicText.byProjectId);
  const atlasByProjectId = useAppSelector((state) => state.atlas.byProjectId);
  const entries = Object.entries(byKey).filter(([key, record]) => {
    const owner = toolsStorageOwner(key);
    return (!owner || owner === ownerKey) && (record.status === "pending" || record.status === "failed");
  });
  const retryState = {
    theme,
    customProductionNiches,
    customProductionTypes,
    capcutTemplates,
    frameAnimationTemplates,
    compilationTemplates,
    preferencesByKey: byKey,
    ownerKey,
    ownerGeneration,
    assets,
    runs,
    quizVideoByProjectId,
    motionByProjectId,
    dynamicTextByProjectId,
    atlasByProjectId,
  };

  if (!entries.length) return null;

  const hasFailures = entries.some(([, record]) => record.status === "failed");
  return (
    <section
      className={hasFailures ? "workspace-error local-persistence-status" : "workspace-hint local-persistence-status"}
      aria-labelledby="local-persistence-status-title"
      aria-live="polite"
    >
      <h2 id="local-persistence-status-title">État des sauvegardes locales</h2>
      <p>Le stockage n’a pas confirmé certaines opérations. Une lecture en échec peut empêcher des données persistées d’être chargées.</p>
      <ul>
        {entries.map(([key, record]) => {
          const retryAction = getLocalPersistenceRetryAction(key, record, retryState);
          const failed = record.status === "failed";
          const operationNote = record.operation === "read"
            ? "Le contenu sauvegardé peut ne pas avoir été chargé dans cette session."
            : record.operation === "remove"
              ? "La suppression n’a pas été confirmée; la valeur précédente peut réapparaître au prochain chargement."
              : "La valeur actuelle n’est pas confirmée dans le stockage local.";
          const dispatchRetry = () => {
            if (!retryAction) return;
            if (retryAction.kind === "theme-write") dispatch(themeChanged(retryAction.value));
            else if (retryAction.kind === "theme-read") dispatch(themeHydrateRequested());
            else if (retryAction.kind === "production-library-write") dispatch(productionLibrariesChanged({ kind: retryAction.library, values: retryAction.values }));
            else if (retryAction.kind === "template-write" && retryAction.library === "capcutTemplates") dispatch(capcutTemplatesChanged(retryAction.values));
            else if (retryAction.kind === "template-write" && retryAction.library === "frameAnimationTemplates") dispatch(frameAnimationTemplatesChanged(retryAction.values));
            else if (retryAction.kind === "template-write" && retryAction.library === "compilationTemplates") dispatch(compilationTemplatesChanged(retryAction.values));
            else if (retryAction.kind === "preferences-read") dispatch(preferencesHydrateRequested());
            else if (retryAction.kind === "tools-snapshot-write") dispatch(toolsSnapshotWriteRequested({ ownerKey: retryAction.ownerKey, ownerGeneration: retryAction.ownerGeneration }));
            else if (retryAction.kind === "tools-snapshot-remove") dispatch(toolsSnapshotRemoveRequested({ ownerKey: retryAction.ownerKey, ownerGeneration: retryAction.ownerGeneration }));
            else if (retryAction.kind === "tools-read") dispatch(toolsHydrateRequested({ ownerKey: retryAction.ownerKey }));
            else if (retryAction.kind === "quiz-video-write") dispatch(quizVideoSnapshotChanged({ projectId: retryAction.projectId, snapshot: retryAction.snapshot }));
            else if (retryAction.kind === "quiz-video-read") dispatch(quizVideoSnapshotHydrateRequested({ projectId: retryAction.projectId }));
            else if (retryAction.kind === "quiz-video-remove") dispatch(quizVideoReset({ projectId: retryAction.projectId }));
            else if (retryAction.kind === "motion-write") dispatch(motionSnapshotChanged({ projectId: retryAction.projectId, snapshot: retryAction.snapshot }));
            else if (retryAction.kind === "motion-read") dispatch(motionSnapshotHydrateRequested({ projectId: retryAction.projectId }));
            else if (retryAction.kind === "motion-remove") dispatch(motionReset({ projectId: retryAction.projectId }));
            else if (retryAction.kind === "dynamic-text-write") dispatch(dynamicTextSnapshotChanged({ projectId: retryAction.projectId, snapshot: retryAction.snapshot }));
            else if (retryAction.kind === "dynamic-text-read") dispatch(dynamicTextSnapshotHydrateRequested({ projectId: retryAction.projectId }));
            else if (retryAction.kind === "dynamic-text-remove") dispatch(dynamicTextReset({ projectId: retryAction.projectId }));
            else if (retryAction.kind === "atlas-write") dispatch(atlasCanvasChanged({ projectId: retryAction.projectId, nodes: retryAction.snapshot.nodes, connections: retryAction.snapshot.connections }));
            else if (retryAction.kind === "atlas-read") dispatch(atlasSnapshotHydrateRequested({ projectId: retryAction.projectId }));
            else if (retryAction.kind === "atlas-remove") dispatch(atlasReset({ projectId: retryAction.projectId }));
          };
          return (
            <li key={key} role={failed ? "alert" : "status"} data-persistence-status={record.status}>
              <strong>{failed ? "Échec" : "En cours"} · {localPersistenceOperationLabel(record.operation)}</strong>
              <code>{key}</code>
              {record.error ? <p>{record.error}</p> : null}
              {failed ? <p>{operationNote}</p> : null}
              {retryAction ? (
                <button type="button" onClick={dispatchRetry}>
                  {retryAction.kind.endsWith("read") ? "Réessayer la lecture" : retryAction.kind.endsWith("remove") ? "Réessayer la suppression" : "Réessayer l’enregistrement"}
                </button>
              ) : null}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
