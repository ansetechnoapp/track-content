"use client";

import { useScopedToolRun } from "../features/studio/use-tools-owner-scope";

import { useEffect, useRef, useState } from "react";
import { failureMessage } from "../features/production/failure-message";
import type { createToolRun } from "../domain/tools-workspace";
import { readableErrorMessage } from "../domain/errors";
import { useAppDispatch } from "../store/hooks";
import { toolRunUpserted } from "../store/tools-slice";
import { useCreateHyperFramesRenderMutation, useCreateToolsArtifactMutation, useHyperFramesRenderQuery } from "../store/api";
import ToolsQueryError from "./tools-query-error";

type HyperFramesWorkspaceProps = {
  projectId: string;
  projectTitle: string;
  linkedDraftId: string;
};

const CHECK_COMMAND = "$env:HYPERFRAMES_NO_TELEMETRY = '1'\npnpm dlx hyperframes@0.8.41 browser ensure\npnpm dlx hyperframes@0.8.41 check --no-browser-gpu";
const RENDER_COMMAND = "$env:HYPERFRAMES_NO_TELEMETRY = '1'\npnpm dlx hyperframes@0.8.41 browser ensure\npnpm dlx hyperframes@0.8.41 render --no-browser-gpu --quality draft --format webm --workers 4 --output renders/hyperframes-lab.webm";
const MP4_COMMAND = "ffmpeg -y -i renders/hyperframes-lab.webm -c:v libopenh264 -pix_fmt yuv420p -r 30 -an renders/hyperframes-lab.mp4";

function CommandCard({ label, command }: { label: string; command: string }) {
  const [copyState, setCopyState] = useState<"idle" | "copied" | "error">("idle");

  async function copyCommand() {
    try {
      await navigator.clipboard.writeText(command);
      setCopyState("copied");
    } catch {
      setCopyState("error");
    }
  }

  return (
    <article className="hyperframes-command-card">
      <div><strong>{label}</strong><button type="button" onClick={() => void copyCommand()}>{copyState === "copied" ? "Copié" : copyState === "error" ? "Copie impossible" : "Copier"}</button></div>
      <pre><code>{command}</code></pre>
    </article>
  );
}

export default function HyperFramesWorkspace({ projectId, projectTitle, linkedDraftId }: HyperFramesWorkspaceProps) {
  const createScopedToolRun = useScopedToolRun();

  const dispatch = useAppDispatch();
  const [quality, setQuality] = useState<"preview" | "final">("preview");
  const [renderId, setRenderId] = useState("");
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const runRef = useRef<ReturnType<typeof createToolRun> | null>(null);
  const artifactedRenderId = useRef("");
  const [createRender, createRenderState] = useCreateHyperFramesRenderMutation();
  const [createArtifact] = useCreateToolsArtifactMutation();
  const {
    currentData: render,
    error: renderQueryError,
    isError: renderQueryIsError,
    isFetching: renderQueryLoading,
    refetch: refetchRender,
  } = useHyperFramesRenderQuery(renderId, { skip: !renderId, pollingInterval: renderId ? 2000 : 0 });
  const renderStatusUnknown = Boolean(renderId && !render && (renderQueryLoading || renderQueryIsError));
  const renderBusy = createRenderState.isLoading
    || renderStatusUnknown
    || Boolean(renderId && render && (render.status === "queued" || render.status === "running"));

  useEffect(() => {
    if (!render || !runRef.current) return;
    if (render.status === "queued" || render.status === "running") {
      dispatch(toolRunUpserted({ ...runRef.current, status: "running", proof: { ...(runRef.current.proof || {}), phase: render.phase, progress: render.progress, jobId: render.jobId }, updatedAt: new Date().toISOString() }));
      return;
    }
    if (render.status === "completed") {
      // The artifact write below owns the terminal status; the MP4 is not
      // marked as complete in the operation journal until it is persisted.
      return;
    } else if (render.status === "failed") {
      const message = render.error || "Le rendu HyperFrames a échoué.";
      dispatch(toolRunUpserted({ ...runRef.current, status: "failed", error: message, updatedAt: new Date().toISOString() }));
      runRef.current = null;
      // This effect synchronizes the failed state of an external RTK Query job.
      // eslint-disable-next-line react-hooks/set-state-in-effect
      setNotice("");
      setError(message);
    }
  }, [dispatch, render]);

  useEffect(() => {
    if (render?.status !== "completed" || artifactedRenderId.current === render.jobId || !render.output) return;
    artifactedRenderId.current = render.jobId;
    const operation = runRef.current;
    void createArtifact({
      projectId,
      toolId: "hyperframes",
      name: render.output.fileName,
      kind: "video",
      mimeType: "video/mp4",
      data: { downloadUrl: render.output.mp4Url, webmUrl: render.output.webmUrl, renderId: render.jobId, quality: render.quality },
      metadata: { sourceName: "HyperFrames", duration: 10, width: 1080, height: 1920, quality: render.quality },
    }).unwrap().then((artifact) => {
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "completed", outputIds: [artifact.artifactId], proof: { ...(operation.proof || {}), phase: render.phase, progress: 1, jobId: render.jobId, fileName: render.output?.fileName || "", persisted: true }, updatedAt: new Date().toISOString() }));
      if (runRef.current?.operationId === operation?.operationId) runRef.current = null;
      setError("");
      setNotice("La démo générique a été rendue et enregistrée dans les résultats du projet actif. Ce n’est pas le rendu de sa composition.");
    }).catch((cause) => {
      const message = `La démo HyperFrames est terminée, mais son résultat n’a pas été enregistré : ${failureMessage(cause, "échec de persistance")}`;
      if (operation) dispatch(toolRunUpserted({ ...operation, status: "failed", error: message, proof: { ...(operation.proof || {}), phase: render.phase, progress: 1, jobId: render.jobId, persisted: false }, updatedAt: new Date().toISOString() }));
      if (runRef.current?.operationId === operation?.operationId) runRef.current = null;
      setError(message);
      setNotice("");
    });
  }, [createArtifact, dispatch, projectId, render]);

  async function startRender() {
    if (renderBusy) return;
    if (!projectId) {
      setError("Un projet Studio actif est nécessaire pour associer les résultats de cette démo.");
      return;
    }
    const run = createScopedToolRun("hyperframes", { projectId, draftId: linkedDraftId }, [], { quality, duration: 10, width: 1080, height: 1920 });
    runRef.current = run;
    dispatch(toolRunUpserted({ ...run, status: "running", proof: { phase: "Démarrage", progress: 0 }, updatedAt: new Date().toISOString() }));
    setError("");
    setNotice("Le rendu de la démo générique démarre. Cette machine peut prendre environ 1 à 2 minutes…");
    setRenderId("");
    try {
      const created = await createRender({ projectId, quality }).unwrap();
      setRenderId(created.jobId);
    } catch (cause) {
      runRef.current = null;
      const message = failureMessage(cause, "Le rendu HyperFrames n’a pas pu démarrer.");
      setError(message);
      setNotice("");
      dispatch(toolRunUpserted({ ...run, status: "failed", error: message, updatedAt: new Date().toISOString() }));
    }
  }

  return (
    <section className="hyperframes-workspace" aria-labelledby="hyperframes-title">
      <header className="hyperframes-workspace-header">
        <div>
          <span className="studio-eyebrow">HYPERFRAMES · HTML → VIDÉO · LOCAL · 0 €</span>
          <h2 id="hyperframes-title">Créer une composition vidéo HTML contrôlable</h2>
          <p>Cette page teste une démo générique dans <code>work/hyperframes-lab</code>. Elle ne rend pas la composition du projet actif. Pour le rendu du projet, utilise le module natif HyperFrames.</p>
        </div>
        <span className="hyperframes-status">DÉMO GÉNÉRIQUE · 10 s · 1080×1920</span>
      </header>

      <div className="hyperframes-context" role="status">
        <span>PROJET ACTIF</span><strong>{projectTitle}</strong><small>Projet Studio : {projectId || "non renseigné"} · Cible CapCut : {linkedDraftId || "facultative pour HyperFrames"}</small>
      </div>

      <div className="hyperframes-grid">
        <section className="hyperframes-preview-card" aria-labelledby="hyperframes-preview-title">
          <div className="hyperframes-card-heading"><div><span>DÉMO DE RÉFÉRENCE · PAS LE RENDU DU PROJET</span><h3 id="hyperframes-preview-title">Exemple HyperFrames</h3></div><a href="/demos/hyperframes-lab.mp4" download="hyperframes-lab.mp4">Télécharger la démo MP4</a></div>
          <video controls playsInline preload="metadata" className="hyperframes-preview" aria-label="Démo HyperFrames générique, indépendante du projet actif">
            <source src={render?.status === "completed" && render.output ? render.output.mp4Url : "/demos/hyperframes-lab.mp4"} type="video/mp4" />
            <source src={render?.status === "completed" && render.output ? render.output.webmUrl : "/demos/hyperframes-lab.webm"} type="video/webm" />
            <track kind="captions" src="/demos/hyperframes-lab.vtt" srcLang="fr" label="Français" default />
          </video>
          <p>{render?.status === "completed" ? "Démo générique rendue depuis cette page : 30 fps, format vertical 9:16, conversion locale OpenH264. Ce fichier ne correspond pas à la composition du projet actif." : "Cette vidéo est une démo de référence, pas le rendu du projet actif. Le bouton de rendu ci-dessous ne traite que cette démo."}</p>
          {render?.status === "completed" && render.output ? <div className="hyperframes-downloads"><a href={render.output.mp4Url} download={render.output.fileName}>Télécharger le MP4 de la démo</a><a href={render.output.webmUrl} download> Télécharger son WebM</a></div> : null}
        </section>

        <section className="hyperframes-info-card" aria-labelledby="hyperframes-info-title">
          <span>PROTOTYPE DE TEST</span><h3 id="hyperframes-info-title">Comment utiliser cette démo</h3>
          <ol><li>La composition de démonstration se trouve dans <code>work/hyperframes-lab/index.html</code>.</li><li>Elle est indépendante du dossier HyperFrames du projet actif.</li><li>Les commandes ci-dessous contrôlent et rendent uniquement cette démo.</li><li>Pour créer le MP4 du projet actif, utilise le module natif HyperFrames.</li></ol>
          <a href="/demos/hyperframes-lab.webm" download="hyperframes-lab.webm">Télécharger la démo WebM</a>
        </section>
      </div>

      <section className="hyperframes-render-panel" aria-labelledby="hyperframes-render-title">
        <div className="hyperframes-card-heading"><div><span>TEST DE RENDU · DÉMO GÉNÉRIQUE</span><h3 id="hyperframes-render-title">Rendre la démo de test</h3></div><small>Chrome + FFmpeg locaux</small></div>
        <div className="hyperframes-render-controls">
          <label htmlFor="hyperframes-quality">Qualité</label>
          <select id="hyperframes-quality" value={quality} onChange={(event) => setQuality(event.target.value as "preview" | "final")} disabled={renderBusy}>
            <option value="preview">Aperçu rapide</option>
            <option value="final">Standard</option>
          </select>
          <button type="button" className="studio-primary-button" onClick={() => void startRender()} disabled={renderBusy || !projectId}>{renderBusy ? `${render?.phase || "Rendu de la démo"} · ${Math.round((render?.progress || 0) * 100)} %` : "Lancer le rendu de la démo"}</button>
        </div>
        {renderQueryLoading && !render ? <p className="workspace-hint" role="status">Lecture de l’état du rendu local…</p> : null}
        {renderQueryIsError ? <ToolsQueryError
          title={render ? "Actualisation du rendu impossible" : "État du rendu local indisponible"}
          message={render
            ? `Le dernier état connu de ce rendu reste affiché. ${readableErrorMessage(renderQueryError, "Le service local n’a pas répondu.")}`
            : `Le rendu peut être encore actif. Relis son état avant de lancer un autre traitement. ${readableErrorMessage(renderQueryError, "Le service local n’a pas répondu.")}`}
          isRetrying={renderQueryLoading}
          onRetry={() => void refetchRender()}
        /> : null}
        {notice ? <p className="hyperframes-render-notice" role="status">{notice}</p> : null}
        {error ? <p className="hyperframes-render-error" role="alert">{error}</p> : null}
      </section>

      <section className="hyperframes-commands" aria-labelledby="hyperframes-commands-title">
        <div className="hyperframes-card-heading"><div><span>AUTOMATISATION LOCALE</span><h3 id="hyperframes-commands-title">Commandes reproductibles</h3></div><small>pnpm · aucune clé API</small></div>
        <div className="hyperframes-command-grid"><CommandCard label="1 · Contrôler" command={CHECK_COMMAND} /><CommandCard label="2 · Rendre WebM" command={RENDER_COMMAND} /><CommandCard label="3 · Convertir MP4" command={MP4_COMMAND} /></div>
      </section>
    </section>
  );
}
