"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import {
  useApproveAudioPipelineRunMutation,
  useApplyAudioPipelineRunToCapcutMutation,
  useAudioPipelineStatusQuery,
  useAudacityHealthQuery,
  useAudacityLinkPreflightMutation,
  useAudacityProjectInfoQuery,
  useAudacityProjectsQuery,
  useConfigureAudacityWatcherMutation,
} from "../store/api";
import { AUDIO_PIPELINE_STATE_LABELS, AUDIO_PIPELINE_VARIANTS, type AudioPipelineRun } from "../domain/audacity-pipeline";
import { StudioContextBarSurface } from "./studio-context-bar";

type AudioPipelineWorkspaceProps = {
  studioProjectId: string;
  studioProjectTitle: string;
  linkedCapcutDraftId: string;
  audacityLink: {
    projectPath: string;
    title: string;
    fingerprint: string;
    appVersion: string;
    selectedTrackId: string;
    selectedTrackName: string;
    watcherEnabled: boolean;
  } | null;
  onAudacityLinkChanged: (link: AudioPipelineWorkspaceProps["audacityLink"]) => Promise<string | null>;
};

const POLL_FALLBACK_MS = 5000;
const LOCAL_PIPELINE_BASE = "/api/audio-pipeline";
const EMPTY_CAPTIONS_TRACK = "data:text/vtt,WEBVTT%0A";

function formatDb(value: number | null | undefined): string {
  return typeof value === "number" && Number.isFinite(value) ? `${value.toFixed(1)} dB` : "—";
}

export default function AudioPipelineWorkspace({ studioProjectId, studioProjectTitle, linkedCapcutDraftId, audacityLink, onAudacityLinkChanged }: AudioPipelineWorkspaceProps) {
  const { data: health } = useAudacityHealthQuery();
  const { data: projects = [], error: projectsError, isFetching: projectsFetching, refetch: refetchProjects } = useAudacityProjectsQuery();
  const [preflight] = useAudacityLinkPreflightMutation();
  const [configureWatcher] = useConfigureAudacityWatcherMutation();
  const [approveRun] = useApproveAudioPipelineRunMutation();
  const [applyToCapcut] = useApplyAudioPipelineRunToCapcutMutation();
  const [selectedProjectPath, setSelectedProjectPath] = useState(audacityLink?.projectPath || "");
  const [selectedTrackId, setSelectedTrackId] = useState(audacityLink?.selectedTrackId || "");
  const [selectedTrackName, setSelectedTrackName] = useState(audacityLink?.selectedTrackName || "");
  const [message, setMessage] = useState<string | null>(null);
  const [linkError, setLinkError] = useState<string | null>(null);
  const [linkBusy, setLinkBusy] = useState(false);
  const [applyBusy, setApplyBusy] = useState(false);
  const eventSourceRef = useRef<EventSource | null>(null);
  const [sseConnected, setSseConnected] = useState(false);

  const projectId = studioProjectId;
  const { data: status, refetch: refetchStatus } = useAudioPipelineStatusQuery(
    { projectId },
    { skip: !projectId, pollingInterval: sseConnected ? 0 : POLL_FALLBACK_MS },
  );
  const { data: linkedProjectInfo, error: projectInfoError } = useAudacityProjectInfoQuery(
    { projectPath: selectedProjectPath, appVersion: health?.detectedVersion },
    { skip: !selectedProjectPath },
  );
  const tracks = useMemo(() => linkedProjectInfo?.tracks || [], [linkedProjectInfo]);
  const projectsEmpty = !projectsError && !projectsFetching && projects.length === 0;
  const gatewayError = projectsError
    ? "La passerelle Audacity est indisponible. Vérifie que le serveur local est démarré."
    : projectInfoError
      ? "La lecture du projet Audacity a échoué. Vérifie qu’Audacity est ouvert avec mod-script-pipe actif."
      : null;

  useEffect(() => {
    if (!projectId) return;
    const source = new EventSource(`${LOCAL_PIPELINE_BASE}/events?projectId=${encodeURIComponent(projectId)}`);
    source.addEventListener("open", () => setSseConnected(true));
    source.addEventListener("error", () => {
      setSseConnected(false);
      // Le navigateur retente seul ; le polling RTK Query sert de repli.
    });
    source.onmessage = () => { void refetchStatus(); };
    eventSourceRef.current = source;
    return () => { source.close(); eventSourceRef.current = null; };
  }, [projectId, refetchStatus]);

  const currentRun = useMemo<AudioPipelineRun | null>(() => status?.runs?.[0] || null, [status]);
  const watcher = status?.watcher || null;
  const watcherIsLinked = Boolean(
    watcher?.watcherEnabled
      && audacityLink?.watcherEnabled
      && watcher.projectPath === audacityLink.projectPath
      && watcher.title === audacityLink.title
      && watcher.selectedTrackId === audacityLink.selectedTrackId,
  );

  async function linkProject() {
    if (!selectedProjectPath) {
      setLinkError("Sélectionne un projet Audacity (.aup3) dans la liste.");
      return;
    }
    setLinkBusy(true);
    setLinkError(null);
    setMessage(null);
    let configuredLink: NonNullable<AudioPipelineWorkspaceProps["audacityLink"]> | null = null;
    try {
      const preflightResult = await preflight({ projectPath: selectedProjectPath, title: studioProjectTitle }).unwrap();
      if (preflightResult.title !== studioProjectTitle) throw new Error("Le titre du projet Audacity doit être exactement identique au titre du projet Studio.");
      setSelectedTrackId(tracks[0]?.trackId || "");
      setSelectedTrackName(tracks[0]?.name || "");
      const watcherResult = await configureWatcher({
        projectId,
        projectPath: preflightResult.projectPath,
        title: studioProjectTitle,
        fingerprint: preflightResult.fingerprint,
        appVersion: preflightResult.appVersion,
        selectedTrackId: tracks[0]?.trackId || "",
        selectedTrackName: tracks[0]?.name || "",
        watcherEnabled: true,
      }).unwrap();
      configuredLink = {
        projectPath: preflightResult.projectPath,
        title: preflightResult.title,
        fingerprint: preflightResult.fingerprint,
        appVersion: preflightResult.appVersion,
        selectedTrackId: watcherResult.selectedTrackId,
        selectedTrackName: watcherResult.selectedTrackName,
        watcherEnabled: watcherResult.watcherEnabled,
      };
      const syncMessage = await onAudacityLinkChanged(configuredLink);
      setMessage(`Projet Audacity lié et surveillé (${preflightResult.appVersion}). Les nouvelles prises sont détectées automatiquement.`);
      if (syncMessage) setLinkError(syncMessage);
    } catch (error) {
      let rollbackMessage = "";
      if (configuredLink) {
        const previousLink = audacityLink;
        const rollback = previousLink || { ...configuredLink, watcherEnabled: false };
        try {
          await configureWatcher({ projectId, ...rollback }).unwrap();
        } catch (rollbackError) {
          const detail = rollbackError instanceof Error ? rollbackError.message : "erreur inconnue";
          rollbackMessage = ` La surveillance n’a pas pu être restaurée ou désactivée automatiquement : ${detail}`;
        }
      }
      const detail = error instanceof Error ? error.message : "La liaison Audacity a échoué.";
      setLinkError(`${detail}${rollbackMessage}`);
    } finally {
      setLinkBusy(false);
    }
  }

  async function approve(runId: string, variantProfile: string | null, audioApproved: boolean, transcriptionApproved: boolean) {
    try {
      await approveRun({ runId, variantProfile, audioApproved, transcriptionApproved }).unwrap();
      await refetchStatus();
      setMessage("Validation enregistrée : l’écriture CapCut reste une action séparée.");
    } catch (error) {
      setLinkError(error instanceof Error ? error.message : "La validation a échoué.");
    }
  }

  async function writeCapcut(run: AudioPipelineRun, variantProfile: string) {
    if (!linkedCapcutDraftId) {
      setLinkError("Le projet Studio n’est pas lié à un projet CapCut avec le même titre.");
      return;
    }
    setApplyBusy(true);
    setLinkError(null);
    try {
      const result = await applyToCapcut({ runId: run.runId, projectId, title: studioProjectTitle, draftId: linkedCapcutDraftId, variantProfile }).unwrap();
      setMessage(`Écriture CapCut vérifiée : ${result.result.timelineCount} miroir(s), piste « ${result.result.trackName} » ajoutée${result.result.textTrackName ? ` + piste texte « ${result.result.textTrackName} »` : ""}.`);
      await refetchStatus();
    } catch (error) {
      setLinkError(error instanceof Error ? error.message : "L’écriture CapCut a échoué.");
    } finally {
      setApplyBusy(false);
    }
  }

  async function download(runId: string, kind: string, name: string) {
    try {
      const response = await fetch(`${LOCAL_PIPELINE_BASE}/runs/${encodeURIComponent(runId)}/file/${encodeURIComponent(kind)}?download=1`, { cache: "no-store" });
      if (!response.ok) throw new Error("Le fichier demandé est indisponible.");
      const blob = await response.blob();
      const objectUrl = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = objectUrl;
      link.download = name;
      link.rel = "noopener";
      document.body.appendChild(link);
      link.click();
      link.remove();
      window.setTimeout(() => URL.revokeObjectURL(objectUrl), 0);
    } catch (error) {
      setLinkError(error instanceof Error ? error.message : "Le téléchargement a échoué.");
    }
  }

  return <section className="ccs-voice-panel ccs-voice-embedded" aria-labelledby="audio-pipeline-title">
    <StudioContextBarSurface surface="tool:audio">
      <span className="studio-contextbar-label"><small>PIPELINE AUDIO · AUDACITY → CAPCUT</small><strong>{currentRun ? AUDIO_PIPELINE_STATE_LABELS[currentRun.state] || currentRun.state : "En veille"}</strong></span>
      <span className="studio-contextbar-spacer" />
      <span className="studio-contextbar-note">{sseConnected ? "Flux direct actif" : "Surveillance par actualisation"}</span>
    </StudioContextBarSurface>
    <div className="ccs-voice-heading">
      <div>
        <p className="ccs-eyebrow">MODULE LOCAL · PRISES AUDACITY</p>
        <h1 id="audio-pipeline-title">Transformer les prises Audacity en voix prêtes pour CapCut.</h1>
        <p>Lie le projet .aup3 du même titre, la surveillance détecte chaque nouvelle prise, produit trois variantes et une transcription, puis écrit dans CapCut après ta validation.</p>
      </div>
      <span className={`ccs-inline-state ${currentRun ? (currentRun.state === "failed" ? "error" : currentRun.state === "verified" ? "ready" : "creating") : ""}`}>{currentRun ? (AUDIO_PIPELINE_STATE_LABELS[currentRun.state] || currentRun.state).toUpperCase() : "VEILLE"}</span>
    </div>

    <section className="ccs-tts-card" aria-labelledby="audacity-link-title">
      <div className="ccs-tts-heading"><div><p className="ccs-eyebrow">LIAISON OBLIGATOIRE</p><h2 id="audacity-link-title">Projet Audacity lié</h2><p>Le titre du .aup3 doit être exactement celui du projet Studio. Un projet Audacity ne peut être lié qu’à un seul projet Studio.</p></div>
        <span className={`ccs-inline-state ${watcherIsLinked ? "ready" : ""}`}>{watcherIsLinked ? "SURVEILLANCE ACTIVE" : "NON LIÉ"}</span></div>
      <div className="ccs-tts-body">
        <div className="ccs-tts-text-column">
          {!projectsEmpty ? <>
            <label className="ccs-field-label" htmlFor="audacity-project-select">Projet Audacity (.aup3)</label>
            <select id="audacity-project-select" className="ccs-text-input" value={selectedProjectPath} onChange={(event) => setSelectedProjectPath(event.target.value)}>
              <option value="">Sélectionner un projet détecté…</option>
              {projects.map((project) => <option key={project.projectPath} value={project.projectPath}>{project.title} · {new Date(project.modifiedAt).toLocaleString("fr-FR")}</option>)}
            </select>
          </> : null}
          {gatewayError ? <small className="ccs-field-note">{gatewayError}</small> : null}
          {projectsEmpty ? <p className="ccs-audacity-empty" role="status"><strong>Aucun projet .aup3 détecté</strong> La détection n’a rien trouvé sous Documents. Dans Audacity, ouvre (ou crée) ton projet puis enregistre-le une fois avec <em>Fichier → Enregistrer le projet</em> en le nommant exactement « {studioProjectTitle} » : il apparaîtra ici. <button type="button" onClick={() => void refetchProjects()}>Relancer la détection</button></p> : null}
          {audacityLink ? <small className="ccs-field-note">Lié : {audacityLink.title} · {audacityLink.appVersion} · piste « {audacityLink.selectedTrackName || "?"} »</small> : null}
        </div>
        <div className="ccs-tts-options">
          <label className="ccs-field-label" htmlFor="audacity-track-select">Piste de prise sélectionnée</label>
          <select id="audacity-track-select" className="ccs-text-input" value={selectedTrackId} onChange={(event) => { const track = tracks.find((item) => item.trackId === event.target.value); setSelectedTrackId(track?.trackId || ""); setSelectedTrackName(track?.name || ""); }}>
            <option value="">Sélectionner une piste…</option>
            {tracks.map((track) => <option key={track.trackId} value={track.trackId}>{track.name} ({track.endSeconds.toFixed(1)} s)</option>)}
          </select>
          <small className="ccs-field-note">Piste sélectionnée : « {selectedTrackName || "aucune"} » · Version : {health?.detectedVersion || (health?.installations?.length ? health.installations.map((install) => install.label).join(", ") : "aucune installation détectée")} · {health?.running ? "Audacity ouvert" : "Audacity fermé"} · pipe {health?.scriptPipeAvailable ? "disponible" : "indisponible (active mod-script-pipe)"}</small>
        </div>
        <div className="ccs-tts-generate-row">
          <button className="ccs-primary-button ccs-tts-full-button" type="button" onClick={() => void linkProject()} disabled={linkBusy || !studioProjectTitle}>{linkBusy ? "Liaison en cours…" : "Lier et surveiller ce projet"}<span>→</span></button>
        </div>
      </div>
    </section>

    {message ? <div className="ccs-message" role="status">{message}</div> : null}
    {linkError ? <div className="ccs-error" role="alert">{linkError}</div> : null}

    {currentRun ? <section className="ccs-tts-card" aria-labelledby="audio-run-title">
      <div className="ccs-tts-heading"><div><p className="ccs-eyebrow">PRISE {currentRun.takeId.slice(0, 13)}</p><h2 id="audio-run-title">Dernière prise détectée</h2><p>Piste « {currentRun.selectedTrackName} » · {currentRun.take.durationSeconds.toFixed(1)} s · état {AUDIO_PIPELINE_STATE_LABELS[currentRun.state] || currentRun.state}</p></div></div>
      <div className="ccs-tts-profile-grid">
        {AUDIO_PIPELINE_VARIANTS.map((variant) => {
          const variantState = currentRun.variants.find((item) => item.profile === variant.key);
          const approved = currentRun.state === "approved" || currentRun.state === "verified";
          return <article key={variant.key} className={`ccs-profile-card is-${variantState?.state === "ready" ? "ready" : variantState?.state === "failed" ? "error" : "processing"}`}>
            <header className="ccs-profile-card-head"><div><span>VARIANTE · {variant.label}</span><strong>{variant.label}</strong><small>{variant.note}</small></div><em>{variantState?.state === "ready" ? "PRÊTE" : variantState?.state === "failed" ? "ÉCHEC" : "TRAITEMENT…"}</em></header>
            {variantState?.state === "ready" ? <>
              <audio controls preload="metadata" src={`${LOCAL_PIPELINE_BASE}/runs/${encodeURIComponent(currentRun.runId)}/file/${encodeURIComponent(`audio-${variant.key}`)}`}><track kind="captions" srcLang="fr" label="Pas de sous-titres audio" src={EMPTY_CAPTIONS_TRACK} />Ton navigateur ne peut pas lire cet audio.</audio>
              <small className="ccs-profile-card-voice">{variantState.engine} · {variantState.durationSeconds?.toFixed(2)} s · écart {variantState.durationDeltaMs} ms · moy {formatDb(variantState.analysis?.after?.meanVolumeDb)} · crête {formatDb(variantState.analysis?.after?.maxVolumeDb)}</small>
              {variantState.warnings.length ? <small className="ccs-profile-card-sync-note">{variantState.warnings.join(" ")}</small> : null}
              <div className="ccs-profile-card-actions">
                <button className="ccs-voice-download" type="button" onClick={() => void download(currentRun.runId, `audio-${variant.key}`, variantState.fileName)}>Télécharger <span>↓</span></button>
                {currentRun.state === "awaiting-validation" ? <button className="ccs-profile-card-step" type="button" onClick={() => void approve(currentRun.runId, variant.key, true, false)}>Valider cette variante<span>→</span></button> : null}
                {approved && (currentRun.capcut?.variantProfile || null) === variant.key ? <small>Validée pour CapCut</small> : null}
                {currentRun.state === "approved" ? <button className="ccs-primary-button" type="button" disabled={applyBusy} onClick={() => void writeCapcut(currentRun, variant.key)}>Écrire dans CapCut</button> : null}
              </div>
            </> : variantState?.state === "failed" ? <p className="ccs-profile-card-error" role="alert">{variantState.warnings.join(" ")}</p> : <div className="ccs-profile-card-pending" aria-live="polite"><span aria-hidden="true">◌</span>Variante « {variant.label} » en cours…</div>}
          </article>;
        })}
      </div>
      {currentRun.transcription ? <div className="ccs-tts-text-audit">
        <strong>✓ Transcription : {currentRun.transcription.cueCount} mots horodatés · {currentRun.transcription.engine}</strong>
        <small>{currentRun.transcription.wordTimecodesComplete ? "Timecodes complets et monotones : la piste texte CapCut est autorisée après validation." : currentRun.transcription.warnings.join(" ")}</small>
        {currentRun.state === "awaiting-validation" && currentRun.transcription.wordTimecodesComplete ? <button className="ccs-secondary-button" type="button" onClick={() => void approve(currentRun.runId, currentRun.variants.find((variant) => variant.state === "ready")?.profile || null, true, true)}>Valider l’audio et la transcription</button> : null}
      </div> : null}
      <div className="ccs-tts-batch-bar">
        <span>Rapports et sorties récupérables ici : prise source, manifeste, transcription.</span>
        <span>
          <button type="button" className="ccs-secondary-button" onClick={() => void download(currentRun.runId, "source", "prise-source.wav")}>Prise source <span>↓</span></button>
          <button type="button" className="ccs-secondary-button" onClick={() => void download(currentRun.runId, "manifest", "manifeste.json")}>Manifeste <span>↓</span></button>
          {currentRun.transcription ? <button type="button" className="ccs-secondary-button" onClick={() => void download(currentRun.runId, "srt", "transcription-mot-par-mot.srt")}>SRT <span>↓</span></button> : null}
          {currentRun.transcription ? <button type="button" className="ccs-secondary-button" onClick={() => void download(currentRun.runId, "cues", "word-cues.json")}>JSON de cues <span>↓</span></button> : null}
        </span>
      </div>
    </section> : watcherIsLinked ? <section className="ccs-tts-card"><p className="ccs-field-note">Surveillance active sur « {watcher?.selectedTrackName || watcher?.title} ». Enregistre une nouvelle prise dans Audacity, elle apparaîtra ici automatiquement.</p></section> : null}
  </section>;
}
