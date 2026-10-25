"use client";

import { useMemo, useState } from "react";
import type { AgentScriptRun, AgentScriptType } from "../domain/agent-scripts";
import type { ContentMediaRecord } from "../domain/content-media";
import { readableErrorMessage } from "../domain/errors";
import { createProductionPlan, type ProductionIntent } from "../domain/production-intent";
import { useAgentScriptsQuery, useCancelAgentScriptMutation, useStartAgentScriptMutation } from "../store/api";
import ProductionPlanPreview from "./production-plan-preview";

const TYPE_LABELS: Record<AgentScriptType, string> = {
  task: "Tâche précise",
  workflow: "Workflow",
  template: "Template",
  utility: "Utilitaire",
};

const STATUS_LABELS: Record<AgentScriptRun["status"], string> = {
  queued: "En attente",
  running: "En cours",
  completed: "Terminé",
  failed: "Échec",
  cancelled: "Annulé",
};

function runStatus(run: AgentScriptRun | undefined): string {
  return run ? STATUS_LABELS[run.status] : "Aucune exécution";
}

function typeIcon(type: AgentScriptType): string {
  return { task: "↗", workflow: "◎", template: "◇", utility: "⌘" }[type];
}

type AgentScriptManagerProps = {
  projectId: string;
  productionIntent?: ProductionIntent | null;
  format?: string;
  channel?: string;
  referenceUrl?: string;
  media?: ContentMediaRecord[];
};

type ManagerMessage = { kind: "status" | "error"; text: string };

export default function AgentScriptManager({ projectId, productionIntent = null, format = "", channel = "", referenceUrl = "", media = [] }: AgentScriptManagerProps) {
  const {
    currentData: data,
    isError: catalogHasError,
    error: catalogQueryError,
    isFetching,
    isLoading,
    refetch,
  } = useAgentScriptsQuery({ projectId }, { pollingInterval: 2000, refetchOnFocus: true });
  const [startScript, startState] = useStartAgentScriptMutation();
  const [cancelScript, cancelState] = useCancelAgentScriptMutation();
  const [selectedId, setSelectedId] = useState("video.preflight");
  const [filter, setFilter] = useState<AgentScriptType | "all">("all");
  const [inputsByScript, setInputsByScript] = useState<Record<string, Record<string, string>>>({});
  const [dryRun, setDryRun] = useState(false);
  const [message, setMessage] = useState<ManagerMessage | null>(null);

  const scripts = useMemo(() => data?.scripts || [], [data?.scripts]);
  const runs = useMemo(() => data?.runs || [], [data?.runs]);
  const catalogError = catalogHasError
    ? readableErrorMessage(catalogQueryError, "Le registre des scripts est indisponible.")
    : null;
  const filteredScripts = useMemo(
    () => scripts.filter((script) => filter === "all" || script.type === filter),
    [filter, scripts],
  );
  const selected = scripts.find((script) => script.id === selectedId) || filteredScripts[0] || scripts[0];
  const productionPlan = useMemo(() => productionIntent ? createProductionPlan({
    intent: productionIntent,
    format,
    channel,
    referenceUrl,
    media,
    registeredScriptIds: scripts.map((script) => script.id),
  }) : null, [channel, format, media, productionIntent, referenceUrl, scripts]);
  const selectedRuns = useMemo(
    () => runs.filter((run) => run.scriptId === selected?.id).slice(0, 3),
    [runs, selected?.id],
  );
  const latestRun = selectedRuns[0];
  const activeSelectedRun = selectedRuns.find((run) => run.status === "queued" || run.status === "running");

  const inputs = selected ? inputsByScript[selected.id] || {} : {};

  async function launch(planOnly = false) {
    if (!selected) return;
    setMessage(null);
    try {
      await startScript({ projectId, scriptId: selected.id, inputs, dryRun: planOnly || dryRun || selected.type === "template" }).unwrap();
      setMessage({
        kind: "status",
        text: planOnly || dryRun || selected.type === "template" ? "Plan enregistré dans le journal." : "Script lancé. Le journal se met à jour automatiquement.",
      });
    } catch (error) {
      setMessage({ kind: "error", text: readableErrorMessage(error, "Le script n’a pas pu être lancé.") });
    }
  }

  async function cancel() {
    if (!activeSelectedRun) return;
    try {
      await cancelScript({ projectId, runId: activeSelectedRun.runId }).unwrap();
      setMessage({ kind: "status", text: "Annulation demandée." });
    } catch (error) {
      setMessage({ kind: "error", text: readableErrorMessage(error, "L’annulation du script a échoué.") });
    }
  }

  return (
    <section className="agent-script-manager" aria-labelledby="agent-script-manager-title">
      <header className="agent-script-manager-header">
        <div>
          <span className="agent-script-eyebrow">REGISTRE LOCAL · AGENTS VIDÉO · 0 €</span>
          <h1 id="agent-script-manager-title">Gestionnaire de scripts</h1>
          <p>Les agents choisissent une tâche déclarée et l’exécutent dans le terminal local. Les tâches légères peuvent se chevaucher; les rendus lourds attendent le budget RAM/CPU partagé. Chaque workflow garde ses étapes ordonnées.</p>
        </div>
          <div className="agent-script-manager-stats" aria-label="Statistiques du registre">
            <strong>{data ? scripts.length : "—"}<small>scripts</small></strong>
            <strong>{data ? scripts.filter((script) => script.type === "workflow").length : "—"}<small>workflows</small></strong>
            <strong>{data ? runs.length : "—"}<small>runs</small></strong>
            <strong>{data ? runs.filter((run) => run.status === "queued" || run.status === "running").length : "—"}<small>actifs</small></strong>
        </div>
      </header>

      {productionPlan ? <ProductionPlanPreview plan={productionPlan} onSelectScript={(scriptId) => {
        setFilter("all");
        setSelectedId(scriptId);
      }} /> : <p className="agent-script-project-no-intent">Ce projet n’a pas d’intention de production enregistrée. Les projets créés avec l’assistant de /tools afficheront ici leur plan et les scripts associés.</p>}

      <div className="agent-script-manager-layout">
        <div className="agent-script-catalog">
          <div className="agent-script-toolbar">
            <div className="agent-script-filters" aria-label="Filtrer les scripts">
              {(["all", "task", "workflow", "template", "utility"] as const).map((value) => (
                <button key={value} type="button" className={filter === value ? "is-active" : ""} onClick={() => setFilter(value)}>
                  {value === "all" ? "Tous" : TYPE_LABELS[value]}
                </button>
              ))}
            </div>
            <button type="button" className="agent-script-refresh" onClick={() => void refetch()} disabled={isFetching}>{isFetching ? "Lecture…" : "Actualiser"}</button>
          </div>
          <section className="agent-script-list" aria-label="Scripts disponibles">
            {!data && !catalogError && (isLoading || isFetching) ? <div className="agent-script-empty" role="status">Chargement du registre des scripts…</div> : null}
            {!data && catalogError ? <div className="agent-script-query-error" role="alert">
              <strong>Registre indisponible</strong>
              <p>{catalogError}</p>
              <button type="button" onClick={() => void refetch()} disabled={isFetching}>{isFetching ? "Nouvel essai…" : "Réessayer"}</button>
            </div> : null}
            {data && catalogError ? <div className="agent-script-query-error" role="alert">
              <strong>Actualisation impossible</strong>
              <p>Les données du projet restent affichées. {catalogError}</p>
              <button type="button" onClick={() => void refetch()} disabled={isFetching}>{isFetching ? "Nouvel essai…" : "Réessayer"}</button>
            </div> : null}
            {data && scripts.length === 0 ? <div className="agent-script-empty" role="status">Le registre ne contient aucun script.</div> : null}
            {data && scripts.length > 0 && filteredScripts.length === 0 ? <div className="agent-script-empty" role="status">Aucun script dans ce filtre.</div> : null}
            {filteredScripts.map((script) => {
              const run = runs.find((candidate) => candidate.scriptId === script.id);
              return <button
                type="button"
                aria-pressed={selected?.id === script.id}
                className={`agent-script-card ${selected?.id === script.id ? "is-selected" : ""}`}
                key={script.id}
                onClick={() => setSelectedId(script.id)}
              >
                <span className="agent-script-card-icon" aria-hidden="true">{typeIcon(script.type)}</span>
                <span className="agent-script-card-copy"><small>{script.family} · {TYPE_LABELS[script.type]}</small><strong>{script.name}</strong><span>{script.description}</span></span>
                <span className={`agent-script-card-status ${run ? "is-" + run.status : ""}`}>{run ? STATUS_LABELS[run.status] : "Prêt"}</span>
              </button>;
            })}
          </section>
        </div>

        {selected ? <aside className="agent-script-inspector" aria-labelledby="agent-script-inspector-title">
          <div className="agent-script-inspector-heading"><div><span>{TYPE_LABELS[selected.type]} · {selected.family}</span><h2 id="agent-script-inspector-title">{selected.name}</h2></div><span className={`agent-script-risk is-${selected.risk}`}>{selected.risk === "read" ? "Lecture seule" : selected.risk === "write" ? "Écriture" : "Rendu"}</span></div>
          <p className="agent-script-description">{selected.description}</p>
          <div className="agent-script-meta"><span><small>Rôle agent</small><strong>{selected.agentRole}</strong></span><span><small>Entrée</small><strong>{selected.entrypoint || selected.commandPreview}</strong></span><span><small>Durée estimée</small><strong>{selected.estimatedDurationSeconds}s</strong></span><span><small>Estimation RAM · CPU</small><strong>{selected.resources.memoryMiB} Mio · {selected.resources.cpuThreads} threads</strong></span></div>

          <div className="agent-script-inspector-block"><span className="agent-script-block-label">COMMANDE RÉSOLUE PAR LE REGISTRE</span>{selected.commandPreview ? <code>{selected.commandPreview}</code> : null}{selected.steps.length ? <ol className="agent-script-steps">{selected.steps.map((step, index) => {
            const isWorkflowStep = typeof step !== "string" && "scriptId" in step;
            const title = typeof step === "string" ? step : isWorkflowStep ? step.label : step.title;
            const detail = typeof step === "string" ? "Étape déclarative" : isWorkflowStep ? step.scriptId : `${step.tool} · ${step.deliverable}`;
            return <li key={isWorkflowStep ? step.scriptId : `${selected.id}-step-${index}`}><i>{String(index + 1).padStart(2, "0")}</i><span>{title}<small>{detail}</small></span></li>;
          })}</ol> : null}</div>

          {selected.inputs.length ? (
            <div className="agent-script-inputs">
              <span className="agent-script-block-label">ENTRÉES DU SCRIPT</span>
              {selected.inputs.map((definition) => {
                const value = inputs[definition.id] || "";
                const updateValue = (nextValue: string) => setInputsByScript((current) => ({
                  ...current,
                  [selected.id]: { ...(current[selected.id] || {}), [definition.id]: nextValue },
                }));
                return (
                  <label key={definition.id}>
                    <span>{definition.label}{definition.required ? " *" : ""}</span>
                    {definition.type === "choice" ? (
                      <select value={value} onChange={(event) => updateValue(event.target.value)}>
                        <option value="">{definition.placeholder || "Choisir une option…"}</option>
                        {(definition.choices || []).map((choice) => <option key={choice} value={choice}>{choice}</option>)}
                      </select>
                    ) : (
                      <input
                        type={definition.type === "number" ? "number" : "text"}
                        min={definition.type === "number" ? definition.minimum : undefined}
                        max={definition.type === "number" ? definition.maximum : undefined}
                        step={definition.type === "number" ? (definition.integer ? 1 : "any") : undefined}
                        value={value}
                        placeholder={definition.placeholder}
                        onChange={(event) => updateValue(event.target.value)}
                      />
                    )}
                    <small>{definition.description || (definition.type === "path" ? "Chemin local, aucun copier-coller shell." : definition.type === "number" ? "Valeur numérique contrôlée avant l’exécution." : definition.type === "choice" ? "Choisir une valeur prédéfinie." : "Valeur transmise comme argument isolé.")}</small>
                  </label>
                );
              })}
            </div>
          ) : null}

          <div className="agent-script-outputs"><span className="agent-script-block-label">SORTIES ATTENDUES</span><div>{selected.outputs.map((output) => <span key={output}>✓ {output}</span>)}</div></div>
          <div className="agent-script-actions"><label className="agent-script-dry-run"><input type="checkbox" checked={dryRun} onChange={(event) => setDryRun(event.target.checked)} /> Prévisualiser sans exécuter</label><div><button type="button" className="agent-script-plan" onClick={() => void launch(true)} disabled={startState.isLoading}>{startState.isLoading ? "Préparation…" : "Préparer le plan"}</button><button type="button" className="agent-script-run-button" onClick={() => void launch(false)} disabled={startState.isLoading || selected.type === "template"}>{startState.isLoading ? "Lancement…" : "Lancer le script"}</button>{activeSelectedRun ? <button type="button" className="agent-script-cancel" onClick={() => void cancel()} disabled={cancelState.isLoading}>{cancelState.isLoading ? "Annulation…" : "Arrêter cette exécution"}</button> : null}</div></div>
          {message ? <p className={`agent-script-message ${message.kind === "error" ? "is-error" : ""}`} role={message.kind === "error" ? "alert" : "status"}>{message.text}</p> : null}

          <div className="agent-script-log-panel"><div><span className="agent-script-block-label">DERNIÈRE EXÉCUTION</span><strong>{runStatus(latestRun)}</strong></div>{latestRun ? <><div className="agent-script-progress">{latestRun.steps.map((step) => <span className={`is-${step.status}`} key={step.stepId} title={step.label} />)}</div><pre>{latestRun.logs.slice(-12).map((line) => `[${line.stream}] ${line.message}`).join("\n") || "En attente du premier journal…"}</pre><p className="agent-script-log-note">Vue bornée : 12 lignes affichées, jusqu’à 500 dans le reçu et 4 000 caractères Unicode par ligne. Le reçu ne constitue pas une archive complète de stdout/stderr.</p>{latestRun.logsTruncated === true ? <p className="agent-script-message is-error" role="status">Journal tronqué par le runner. Lignes écartées comptabilisées : {latestRun.droppedLogLines ?? "inconnu"}; caractères retirés au-delà de la limite par ligne : {latestRun.droppedLogCharacters ?? "inconnu"}. Les pertes antérieures à la disponibilité des compteurs peuvent être inconnues.</p> : latestRun.logsTruncated === undefined ? <p className="agent-script-message" role="status">État de troncature inconnu pour cette ancienne exécution : aucun compteur n’est enregistré.</p> : null}</> : <p>Aucune exécution pour ce script. Le plan et les logs restent séparés par projet.</p>}</div>
        </aside> : null}
      </div>
    </section>
  );
}
