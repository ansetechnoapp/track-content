"use client";

import { useSearchParams } from "next/navigation";
import Image from "next/image";
import type { FormEvent } from "react";
import { useMemo, useState } from "react";
import {
  initialThoughtTree as initialState,
  newThoughtTree,
  type ThoughtTree as V3State,
  type ThoughtSource as Source,
  type ThoughtVariant as Variant,
} from "../domain/thought-tree";
import type { ProductionAsset } from "../domain/content-production";
import {
  productionWorkspace,
  useProductionWorkspace,
} from "../features/production/workspace-store";
import ProductionSyncStatus from "./production-sync-status";
import { StudioContextBarSurface } from "./studio-context-bar";
import type { StudioRoute } from "../features/studio/studio-session";

type V3Tab =
  | "map"
  | "thoughts"
  | "sources"
  | "channels"
  | "variants"
  | "production";
type BranchKey =
  | "idea"
  | "source"
  | "analysis"
  | "variants"
  | "method"
  | "guardrails"
  | "next";
const tabs: Array<{ key: V3Tab; label: string; detail: string }> = [
  { key: "map", label: "Carte", detail: "Relations" },
  { key: "thoughts", label: "Pensées", detail: "Capture libre" },
  { key: "sources", label: "Sources", detail: "Vidéos étudiées" },
  { key: "channels", label: "Chaînes", detail: "À explorer" },
  { key: "variants", label: "Variantes", detail: "Transformer" },
  { key: "production", label: "Production", detail: "Vers V2" },
];

const branchContent: Record<
  BranchKey,
  {
    eyebrow: string;
    title: string;
    intro: string;
    items: Array<[string, string]>;
  }
> = {
  idea: {
    eyebrow: "NOYAU",
    title: "La pensée devient une idée",
    intro:
      "Le centre garde l’intention éditoriale pendant toute l’exploration.",
    items: [
      ["Question", initialState.ideaQuestion],
      ["Niche", initialState.niche],
      ["Public", initialState.audience],
    ],
  },
  source: {
    eyebrow: "01 · DÉCLENCHEUR",
    title: "D’où vient l’idée ?",
    intro: "La référence est conservée comme source d’étude, avec ses limites.",
    items: [
      ["Plateforme", "TikTok · chaîne à retrouver"],
      ["Élément retenu", "Visite subjective + progression + révélation"],
      [
        "Écart original",
        "Maison, images, personnages et narration propres au projet",
      ],
    ],
  },
  analysis: {
    eyebrow: "02 · COMPRENDRE",
    title: "Faits et hypothèses séparés",
    intro: "La carte montre ce qui est observé et ce qui reste à vérifier.",
    items: [
      ["Faits", "Format vertical, présence humaine, progression par étapes"],
      [
        "Hypothèse",
        "L’attente du résultat peut aider à maintenir la curiosité",
      ],
      [
        "Contre-exemple",
        "Un autre contenu de la même famille pourrait ne pas utiliser de révélation finale",
      ],
    ],
  },
  variants: {
    eyebrow: "03 · TRANSFORMER",
    title: "Plusieurs sorties possibles",
    intro: "Une inspiration peut devenir une famille de contenus originaux.",
    items: [
      ["Famille", "Récit, gestes, carnet de chantier"],
      ["Choix actuel", "Récit de la maison"],
      ["Critère", "Différence avec la source + faisabilité à 0 €"],
    ],
  },
  method: {
    eyebrow: "04 · RÉALISER",
    title: "Une méthode praticable",
    intro:
      "La variante est reliée aux images, prompts, outils et étapes du projet.",
    items: [
      ["Assets", "Images originales de la rénovation"],
      ["Montage", "CapCut · vertical 9:16"],
      [
        "Ressources",
        "Tester une génération image-vers-vidéo gratuite, sans carte bancaire",
      ],
    ],
  },
  guardrails: {
    eyebrow: "05 · SÉCURISER",
    title: "Preuves et garde-fous",
    intro: "L’idée doit rester originale, vérifiable et récupérable.",
    items: [
      ["Source", "Référence d’étude, pas un asset de publication"],
      ["Droits", "Musique et assets à documenter avant publication"],
      [
        "Confiance",
        "Chaîne source non identifiée · aucune performance inventée",
      ],
    ],
  },
  next: {
    eyebrow: "06 · DÉCIDER",
    title: "La prochaine expérience",
    intro: "La carte se termine par une action observable.",
    items: [
      ["Test", "Créer un premier clip image-vers-vidéo de 5 secondes"],
      ["À observer", "Continuité, mouvement, compréhension et défauts"],
      ["Suite", "Conserver le résultat et ajuster le prompt dans la V2"],
    ],
  },
};

export default function ContentThoughtTreeV3({
  embedded = false,
  projectId: controlledProjectId = "",
  ideaId: controlledIdeaId = "",
  onNavigate,
  showSyncStatus = !embedded,
}: {
  embedded?: boolean;
  projectId?: string;
  ideaId?: string;
  onNavigate?: (next: Partial<StudioRoute>) => void;
  showSyncStatus?: boolean;
} = {}) {
  const workspace = useProductionWorkspace();
  const search = useSearchParams();
  const [chosenIdeaId, setIdeaId] = useState("");
  const ideaId = controlledIdeaId || chosenIdeaId || search.get("ideaId") || "";
  const state =
    workspace.trees.find((t) => t.ideaId === ideaId) ??
    workspace.trees.find((t) => !t.status.startsWith("Archivée")) ??
    workspace.trees[0] ??
    initialState;
  const setState = (update: V3State | ((current: V3State) => V3State)) =>
    productionWorkspace.saveTree(
      typeof update === "function" ? update(state) : update,
    );
  const linkedProjects = workspace.projects.filter(
    (p) => p.origin?.ideaId === state.ideaId,
  );
  const selectedVariantId =
    state.variants.find((v) => v.selected)?.id ?? state.variants[0]?.id;
  const linked = linkedProjects.find(
    (p) => p.origin?.variantId === selectedVariantId,
  );
  const renovationAssets = linked?.assets ?? [];
  const [showArchived, setShowArchived] = useState(false);
  const [targetProjectId, setTargetProjectId] = useState("");
  const [promoting, setPromoting] = useState(false);
  const [activeTab, setActiveTab] = useState<V3Tab>("map");
  const [activeBranch, setActiveBranch] = useState<BranchKey>("idea");
  const [selectedSourceId, setSelectedSourceId] = useState("source-1");
  const [selectedAssetId, setSelectedAssetId] = useState("");
  const [thoughtDraft, setThoughtDraft] = useState("");
  const [sourceDraft, setSourceDraft] = useState({
    title: "",
    platform: "YouTube",
    channel: "",
    url: "",
  });
  const [notice, setNotice] = useState("");

  async function promote() {
    setPromoting(true);
    try {
      await productionWorkspace.flushDocument("idea", state.ideaId);
      const current = productionWorkspace
        .get()
        .trees.find((t) => t.ideaId === state.ideaId)!;
      if (targetProjectId)
        await productionWorkspace.flushDocument("project", targetProjectId);
      const response = await fetch(`/api/ideas/trees/${state.ideaId}/promote`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          variantId: selectedVariantId,
          expectedRevision: current.revision,
          targetProjectId: targetProjectId || undefined,
        }),
      });
      const body = (await response.json()) as {
        project: import("../domain/content-production").ContentProductionProject;
        error?: string;
      };
      if (!response.ok) throw new Error(body.error);
      productionWorkspace.acceptProject(body.project);
      if (onNavigate) onNavigate({ environment: "production", projectId: body.project.projectId });
      else window.location.assign(`/v2?projectId=${body.project.projectId}`);
    } catch (error) {
      setNotice(
        error instanceof Error ? error.message : "Transfert impossible.",
      );
    } finally {
      setPromoting(false);
    }
  }

  function createIdea() {
    const tree = newThoughtTree(crypto.randomUUID());
    setState(tree);
    setIdeaId(tree.ideaId);
    if (onNavigate) {
      onNavigate({ environment: "idea", projectId: controlledProjectId, ideaId: tree.ideaId });
    } else {
      window.history.replaceState(null, "", `/v3?ideaId=${tree.ideaId}`);
    }
  }

  function toggleArchive() {
    setState({
      ...state,
      status: state.status.startsWith("Archivée") ? "À explorer" : "Archivée",
    });
  }
  const selectedSource =
    state.sources.find((source) => source.id === selectedSourceId) ||
    state.sources[0];
  const selectedAsset =
    renovationAssets.find((asset) => asset.id === selectedAssetId) ||
    renovationAssets[0];
  const selectedVariant =
    state.variants.find((variant) => variant.selected) || state.variants[0];
  const liveItems: Record<BranchKey, Array<[string, string]>> = {
    idea: [
      ["Question", state.ideaQuestion],
      ["Niche", state.niche],
      ["Public", state.audience],
    ],
    source: state.sources.map((source) => [source.title, source.note]),
    analysis: [
      ["Observations", state.observations.join(" · ")],
      ["Hypothèses", state.hypotheses.join(" · ")],
    ],
    variants: state.variants.map((v) => [v.title, v.angle]),
    method: [
      ["Projet lié", linked?.title ?? "Aucun projet transféré"],
      ["Images", String(renovationAssets.length)],
      ["Montage", "CapCut · manuel"],
    ],
    guardrails: [
      ["Provenance", linked?.referenceUrl || "À documenter dans le Studio"],
      ["Droits", linked?.rightsNote || "À vérifier"],
    ],
    next: [
      [
        "Dernier apprentissage",
        linked?.workflow.learnings.at(-1)?.observation ||
          "Préparer un essai, importer son résultat et noter une observation.",
      ],
      [
        "Suite",
        linked?.workflow.learnings.at(-1)?.nextAction ||
          "Comparer les résultats dans le Deck.",
      ],
    ],
  };
  const selectedBranch = {
    ...branchContent[activeBranch],
    items: liveItems[activeBranch],
  };

  const counts = useMemo(
    () => ({
      thoughts: state.thoughts.length,
      sources: state.sources.length,
      variants: state.variants.length,
    }),
    [state],
  );

  function setMessage(message: string) {
    setNotice(message);
    window.setTimeout(() => setNotice(""), 2400);
  }

  function addThought(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const text = thoughtDraft.trim();
    if (!text) return;
    setState((current) => ({
      ...current,
      thoughts: [
        {
          id: `thought-${Date.now()}`,
          text,
          createdAt: new Date().toISOString().slice(0, 10),
        },
        ...current.thoughts,
      ],
    }));
    setThoughtDraft("");
    setMessage("Pensée ajoutée à l’arbre.");
  }

  function addSource(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!sourceDraft.title.trim()) return;
    const source: Source = {
      id: `source-${Date.now()}`,
      title: sourceDraft.title.trim(),
      platform: sourceDraft.platform,
      channel: sourceDraft.channel.trim() || "Compte non identifié",
      url: sourceDraft.url.trim(),
      status: sourceDraft.channel.trim() ? "À examiner" : "Source partielle",
      note: "Source ajoutée manuellement. Son intérêt doit être documenté sur un échantillon.",
      image: null,
    };
    setState((current) => ({
      ...current,
      sources: [source, ...current.sources],
    }));
    setSelectedSourceId(source.id);
    setSourceDraft({ title: "", platform: "YouTube", channel: "", url: "" });
    setMessage("Source reliée à l’idée travaillée.");
  }

  async function copyPrompt() {
    if (!selectedAsset) return;
    try {
      await navigator.clipboard.writeText(selectedAsset.prompt);
      setMessage("Prompt vidéo copié.");
    } catch {
      setMessage("La copie automatique n’est pas disponible.");
    }
  }

  function downloadText(fileName: string, content: string, type: string) {
    const url = URL.createObjectURL(new Blob([content], { type }));
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = fileName;
    anchor.click();
    URL.revokeObjectURL(url);
  }

  function exportTree(format: "json" | "md") {
    if (format === "json")
      downloadText(
        "arbre-pensee-v3.json",
        JSON.stringify(state, null, 2),
        "application/json",
      );
    else
      downloadText(
        "arbre-pensee-v3.md",
        buildMarkdownExport(state),
        "text/markdown;charset=utf-8",
      );
    setMessage(`Export ${format.toUpperCase()} prêt.`);
  }

  function chooseVariant(id: string) {
    setState((current) => ({
      ...current,
      variants: current.variants.map((variant) => ({
        ...variant,
        selected: variant.id === id,
      })),
    }));
    setMessage("Variante choisie et conservée dans la décision.");
  }

  if (
    workspace.hydrated &&
    ideaId &&
    !workspace.trees.some((t) => t.ideaId === ideaId)
  )
    return (
      <main className={`v3-app-shell ${embedded ? "v3-embedded" : ""}`}>
        {showSyncStatus ? <ProductionSyncStatus /> : null}
        <p>
          Idée introuvable. {onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "idea", projectId: controlledProjectId })}>Retour à la bibliothèque</button> : <a href="/v3">Retour à la bibliothèque</a>}
        </p>
      </main>
    );
  if (!workspace.hydrated)
    return (
      <main className={`v3-app-shell ${embedded ? "v3-embedded" : ""}`}>
        {showSyncStatus ? <ProductionSyncStatus /> : null}
      </main>
    );
  return (
    <main className={`v3-app-shell ${embedded ? "v3-embedded" : ""}`}>
      {embedded ? (
        <StudioContextBarSurface surface="idea">
          <span className="studio-contextbar-label"><small>IDÉE ACTIVE</small><strong>{state.ideaTitle || "Sans titre"}</strong></span>
          <label className="studio-contextbar-control studio-contextbar-grow">
            <span className="sr-only">Changer d’idée active</span>
            <select
              className="studio-contextbar-select"
              aria-label="Idée active"
              value={state.ideaId}
              onChange={(event) => {
                setIdeaId(event.target.value);
                onNavigate?.({ environment: "idea", projectId: controlledProjectId, ideaId: event.target.value });
              }}
            >
              {workspace.trees
                .filter((tree) => showArchived || !tree.status.startsWith("Archivée") || tree.ideaId === state.ideaId)
                .map((tree) => <option key={tree.ideaId} value={tree.ideaId}>{tree.ideaTitle}</option>)}
            </select>
          </label>
          <button type="button" className="studio-contextbar-action" onClick={() => setShowArchived((current) => !current)}>{showArchived ? "Masquer les archives" : "Voir les archives"}</button>
          <span className="studio-contextbar-spacer" />
          <button type="button" className="studio-contextbar-action studio-contextbar-primary" onClick={createIdea}>＋ Nouvelle idée</button>
          <details className="studio-contextbar-menu">
            <summary className="studio-contextbar-action" aria-label="Plus d’actions">Actions <span aria-hidden="true">⌄</span></summary>
            <div className="studio-contextbar-menu-panel">
              <button type="button" className="studio-contextbar-menu-action studio-contextbar-danger" onClick={toggleArchive}>{state.status.startsWith("Archivée") ? "Restaurer cette idée" : "Archiver cette idée"}</button>
            </div>
          </details>
        </StudioContextBarSurface>
      ) : null}
      <header className="v3-topbar">
        <a
          className="v3-brand"
          href="/v3"
          aria-label="Arbre de pensée de contenu, accueil V3"
        >
          <span className="v3-brand-mark" aria-hidden="true">
            ✦
          </span>
          <span>
            <strong>ARBRE DE PENSÉE</strong>
            <small>CONTENT ATLAS · V3</small>
          </span>
        </a>
        <div className="v3-topbar-links">
          <span className="v3-local-state">
            <i aria-hidden="true" /> Médias locaux · projet actif
          </span>
          <a href="/v1">V1 Veille</a>
          <a href="/v2">V2 Production</a>
        </div>
      </header>

      <div className="v3-layout">
        <aside className="v3-sidebar">
          <div className="v3-sidebar-context">
            <span>IDÉE TRAVAILLÉE</span>
            <strong>{state.ideaTitle}</strong>
            <small>
              {state.status} · {state.niche}
            </small>
          </div>
          <nav className="v3-tab-nav" aria-label="Espaces de l’arbre de pensée">
            <span className="v3-nav-label">EXPLORER</span>
            {tabs.map((tab) => (
              <button
                key={tab.key}
                type="button"
                className={activeTab === tab.key ? "active" : ""}
                onClick={() => setActiveTab(tab.key)}
              >
                <span className="v3-tab-icon" aria-hidden="true">
                  {tab.key === "map"
                    ? "⌘"
                    : tab.key === "thoughts"
                      ? "✎"
                      : tab.key === "sources"
                        ? "◈"
                        : tab.key === "channels"
                          ? "◎"
                          : tab.key === "variants"
                            ? "◇"
                            : "▶"}
                </span>
                <span>
                  <strong>{tab.label}</strong>
                  <small>{tab.detail}</small>
                </span>
                <i aria-hidden="true">{activeTab === tab.key ? "●" : ""}</i>
              </button>
            ))}
          </nav>
          <div className="v3-sidebar-spacer" />
          <div className="v3-sidebar-links">
            <a href="/v2">← Ouvrir le Studio V2</a>
            <a href="/v1">← Ouvrir la veille V1</a>
          </div>
          <small className="v3-sidebar-footnote">
            Capture libre · sources datées · 0 €
          </small>
        </aside>

        <section className="v3-content">
          {showSyncStatus ? <ProductionSyncStatus /> : null}
          <div className="production-cross-links">
            <label>
              Idée active{" "}
              <select
                aria-label="Idée active"
                value={state.ideaId}
                onChange={(e) => {
                  setIdeaId(e.target.value);
                  if (onNavigate) onNavigate({ environment: "idea", projectId: controlledProjectId, ideaId: e.target.value });
                  else window.history.replaceState(null, "", `/v3?ideaId=${e.target.value}`);
                }}
              >
                {workspace.trees
                  .filter(
                    (t) =>
                      showArchived ||
                      !t.status.startsWith("Archivée") ||
                      t.ideaId === state.ideaId,
                  )
                  .map((t) => (
                    <option key={t.ideaId} value={t.ideaId}>
                      {t.ideaTitle}
                    </option>
                  ))}
              </select>
            </label>
            <button
              type="button"
              onClick={() => {
                createIdea();
              }}
            >
              Nouvelle idée
            </button>
            <button
              type="button"
              onClick={() => setShowArchived(!showArchived)}
            >
              {showArchived ? "Masquer les archives" : "Voir les archives"}
            </button>
            <button
              type="button"
              onClick={toggleArchive}
            >
              {state.status.startsWith("Archivée")
                ? "Restaurer cette idée"
                : "Archiver cette idée"}
            </button>
          </div>
          <details className="production-editor">
            <summary>Modifier l’intention et les observations</summary>
            {(
              [
                ["ideaTitle", "Titre de l’idée"],
                ["ideaQuestion", "Question à explorer"],
                ["niche", "Niche"],
                ["audience", "Public"],
                ["destination", "Destination"],
              ] as const
            ).map(([field, label]) => (
              <label key={field}>
                {label}
                <input
                  value={state[field]}
                  onChange={(e) =>
                    setState({ ...state, [field]: e.target.value })
                  }
                />
              </label>
            ))}
            <label>
              Observations · une par ligne
              <textarea
                value={state.observations.join("\n")}
                onChange={(e) =>
                  setState({
                    ...state,
                    observations: e.target.value.split("\n"),
                  })
                }
              />
            </label>
            <label>
              Hypothèses · une par ligne
              <textarea
                value={state.hypotheses.join("\n")}
                onChange={(e) =>
                  setState({ ...state, hypotheses: e.target.value.split("\n") })
                }
              />
            </label>
          </details>
          <div className="v3-page-heading">
            <div>
              <p className="v3-eyebrow">
                STUDIO V3 <b>/</b>{" "}
                {tabs.find((tab) => tab.key === activeTab)?.label.toUpperCase()}
              </p>
              <h2>
                {activeTab === "map"
                  ? "Voir comment une pensée devient un contenu."
                  : activeTab === "production"
                    ? "Préparer la suite dans V2."
                    : tabs.find((tab) => tab.key === activeTab)?.label}
              </h2>
              <p>
                {activeTab === "map"
                  ? "Relier une source, comprendre un mécanisme, transformer l’idée et décider de la prochaine expérience."
                  : "Garder le contexte, les preuves et les décisions dans le même espace."}
              </p>
            </div>
            <div className="v3-heading-actions">
              <span className="v3-counter">
                <strong>{counts.thoughts}</strong> pensée ·{" "}
                <strong>{counts.sources}</strong> source ·{" "}
                <strong>{counts.variants}</strong> variantes
              </span>
              <button
                className="v3-primary-button"
                type="button"
                onClick={() => {
                  setActiveTab("thoughts");
                  setTimeout(
                    () => document.getElementById("v3-thought-input")?.focus(),
                    0,
                  );
                }}
              >
                + Capturer une pensée
              </button>
            </div>
          </div>

          <div
            className="v3-tab-strip"
            role="tablist"
            aria-label="Vues de la V3"
          >
            {tabs.map((tab) => (
              <button
                key={tab.key}
                type="button"
                role="tab"
                aria-selected={activeTab === tab.key}
                className={activeTab === tab.key ? "active" : ""}
                onClick={() => setActiveTab(tab.key)}
              >
                {tab.label}
              </button>
            ))}
          </div>

          {activeTab === "map" ? (
            <MapView
              state={state}
              activeBranch={activeBranch}
              selectedBranch={selectedBranch}
              onBranch={setActiveBranch}
              onTab={setActiveTab}
            />
          ) : null}
          {activeTab === "thoughts" ? (
            <ThoughtsView
              state={state}
              draft={thoughtDraft}
              setDraft={setThoughtDraft}
              onAdd={addThought}
            />
          ) : null}
          {activeTab === "sources" ? (
            <SourcesView
              state={state}
              selectedSource={selectedSource}
              selectedSourceId={selectedSourceId}
              setSelectedSourceId={setSelectedSourceId}
              draft={sourceDraft}
              setDraft={setSourceDraft}
              onAdd={addSource}
            />
          ) : null}
          {activeTab === "channels" ? (
            <ChannelsView
              source={selectedSource}
              state={state}
              onOpenSources={() => setActiveTab("sources")}
            />
          ) : null}
          {activeTab === "variants" ? (
            <VariantsView
              state={state}
              selectedVariant={selectedVariant}
              onChoose={chooseVariant}
            />
          ) : null}
          {activeTab === "production" ? (
            <ProductionView
              assets={renovationAssets}
              projectId={linked?.projectId}
              selectedAsset={selectedAsset}
              selectedAssetId={selectedAssetId}
              onAsset={setSelectedAssetId}
              selectedVariant={selectedVariant}
              onCopy={copyPrompt}
              onExport={(format) => exportTree(format)}
              onNavigate={onNavigate}
            />
          ) : null}

          {activeTab === "variants" ? (
            <details className="production-editor">
              <summary>Créer ou modifier les variantes</summary>
              {state.variants.map((v) => (
                <fieldset key={v.id}>
                  <legend>{v.title}</legend>
                  {(
                    [
                      ["title", "Titre"],
                      ["angle", "Angle"],
                      ["audience", "Public"],
                      ["difference", "Originalité"],
                      ["effort", "Effort"],
                    ] as const
                  ).map(([field, label]) => (
                    <label key={field}>
                      {label}
                      <textarea
                        value={v[field]}
                        onChange={(e) =>
                          setState({
                            ...state,
                            variants: state.variants.map((item) =>
                              item.id === v.id
                                ? { ...item, [field]: e.target.value }
                                : item,
                            ),
                          })
                        }
                      />
                    </label>
                  ))}
                </fieldset>
              ))}
              <button
                type="button"
                onClick={() =>
                  setState({
                    ...state,
                    variants: [
                      ...state.variants,
                      {
                        id: crypto.randomUUID(),
                        title: "Nouvelle variante",
                        angle: "",
                        audience: state.audience,
                        difference: "",
                        effort: "À estimer",
                        selected: false,
                      },
                    ],
                  })
                }
              >
                Ajouter une variante
              </button>
            </details>
          ) : null}
          <section className="production-editor">
            <h2>De cette variante à la production</h2>
            {linked ? (
              <>
                {onNavigate ? (
                  <button type="button" onClick={() => onNavigate({ environment: "production", projectId: linked.projectId })}>
                    Ouvrir {linked.title} →
                  </button>
                ) : <a href={`/v2?projectId=${linked.projectId}`}>Ouvrir {linked.title} →</a>}
                <p>
                  Origine conservée à la révision {linked.origin?.ideaRevision}.
                  Les changements de l’idée ne remplacent pas le brief déjà
                  travaillé.
                </p>
                {onNavigate ? (
                  <button type="button" onClick={() => onNavigate({ environment: "operations", projectId: linked.projectId })}>
                    Essais et validations →
                  </button>
                ) : <a href={`/v2/dola?projectId=${linked.projectId}`}>Essais et validations →</a>}
              </>
            ) : (
              <>
                <label>
                  Destination du transfert
                  <select
                    value={targetProjectId}
                    onChange={(e) => setTargetProjectId(e.target.value)}
                  >
                    <option value="">
                      Créer un projet pour cette variante
                    </option>
                    {workspace.projects
                      .filter((p) => !p.origin && !p.archivedAt)
                      .map((p) => (
                        <option value={p.projectId} key={p.projectId}>
                          Relier au projet existant : {p.title}
                        </option>
                      ))}
                  </select>
                </label>
                <p>
                  Relier un projet existant conserve ses scènes, son brief et
                  tous ses fichiers.
                </p>
                <button
                  type="button"
                  disabled={promoting || !selectedVariantId}
                  onClick={() => void promote()}
                >
                  {promoting ? "Enregistrement…" : "Préparer dans le Studio"}
                </button>
              </>
            )}
            <h3>Retours de production</h3>
            {linkedProjects.flatMap((p) =>
              p.workflow.learnings.map((l) => (
                <article key={l.id}>
                  <strong>{p.title}</strong>
                  <p>{l.observation}</p>
                  <p>{l.conclusion}</p>
                  <p>Prochaine action : {l.nextAction || "À définir"}</p>
                </article>
              )),
            )}
            {!linkedProjects.some((p) => p.workflow.learnings.length) ? (
              <p>
                Aucun retour enregistré. Les observations du Deck apparaîtront
                ici.
              </p>
            ) : null}
          </section>
          <div className="v3-bottom-note" aria-live="polite">
            <span aria-hidden="true">i</span>
            <p>
              <strong>Principe de provenance.</strong> Une source sert à
              comprendre. Les images et prompts de production doivent rester
              consultables, copiables, téléchargeables et rattachés à une
              création originale.
            </p>
          </div>
          {notice ? (
            <div className="v3-toast" role="status">
              {notice}
            </div>
          ) : null}
        </section>
      </div>
    </main>
  );
}

function MapView({
  state,
  activeBranch,
  selectedBranch,
  onBranch,
  onTab,
}: {
  state: V3State;
  activeBranch: BranchKey;
  selectedBranch: (typeof branchContent)[BranchKey];
  onBranch: (branch: BranchKey) => void;
  onTab: (tab: V3Tab) => void;
}) {
  return (
    <div className="v3-map-layout">
      <section className="v3-map-panel" aria-label="Carte de l’idée">
        <div className="v3-panel-heading">
          <div>
            <p className="v3-eyebrow">CARTE CENTRÉE</p>
            <h2>{state.ideaTitle}</h2>
            <p>Idée active · les branches restent dépliables</p>
          </div>
          <span className="v3-source-badge">
            {state.sources.length} source{state.sources.length > 1 ? "s" : ""}{" "}
            reliée{state.sources.length > 1 ? "s" : ""}
          </span>
        </div>
        <div className="v3-map-canvas">
          <div className="v3-map-column v3-map-left">
            <MapNode
              node={{
                key: "source",
                className: "v3-node-source",
                step: "01 · DÉCLENCHEUR",
                title: "Sources & chaînes",
                copy: "Vidéo, réseau, compte, passage",
              }}
              active={activeBranch === "source"}
              onClick={() => onBranch("source")}
            />
            <span className="v3-connector-label">inspire</span>
            <MapNode
              node={{
                key: "analysis",
                className: "v3-node-analysis",
                step: "02 · COMPRENDRE",
                title: "Observations",
                copy: "Faits, hypothèses, contre-exemples",
              }}
              active={activeBranch === "analysis"}
              onClick={() => onBranch("analysis")}
            />
          </div>
          <div className="v3-map-core">
            <MapNode
              node={{
                key: "idea",
                className: "v3-node-idea",
                step: "NOYAU DE L’IDÉE",
                title: state.ideaTitle,
                copy: state.ideaQuestion,
              }}
              active={activeBranch === "idea"}
              onClick={() => onBranch("idea")}
            />
            <span className="v3-core-label">Idée travaillée</span>
          </div>
          <div className="v3-map-column v3-map-right">
            <MapNode
              node={{
                key: "variants",
                className: "v3-node-variants",
                step: "03 · TRANSFORMER",
                title: "Variantes",
                copy: "Angles, formats, familles",
              }}
              active={activeBranch === "variants"}
              onClick={() => onBranch("variants")}
            />
            <span className="v3-connector-label">transforme</span>
            <MapNode
              node={{
                key: "method",
                className: "v3-node-method",
                step: "04 · RÉALISER",
                title: "Méthode",
                copy: "Assets, outils, temps, effort",
              }}
              active={activeBranch === "method"}
              onClick={() => onBranch("method")}
            />
          </div>
          <div className="v3-map-bottom">
            <MapNode
              node={{
                key: "guardrails",
                className: "v3-node-guardrails",
                step: "05 · SÉCURISER",
                title: "Preuves",
                copy: "Droits, originalité, faits",
              }}
              active={activeBranch === "guardrails"}
              onClick={() => onBranch("guardrails")}
            />
            <span>→</span>
            <MapNode
              node={{
                key: "next",
                className: "v3-node-next",
                step: "06 · DÉCIDER",
                title: "Expérience suivante",
                copy: "Test, résultat, apprentissage",
              }}
              active={activeBranch === "next"}
              onClick={() => onBranch("next")}
            />
          </div>
        </div>
        <div className="v3-map-legend">
          <span>
            <i className="source" />
            Comprendre
          </span>
          <span>
            <i className="transform" />
            Transformer
          </span>
          <span>
            <i className="make" />
            Réaliser
          </span>
          <span>
            <i className="proof" />
            Sécuriser
          </span>
        </div>
      </section>
      <aside className="v3-inspector" aria-live="polite">
        <p className="v3-eyebrow">{selectedBranch.eyebrow}</p>
        <h2>{selectedBranch.title}</h2>
        <p className="v3-inspector-intro">{selectedBranch.intro}</p>
        <div className="v3-detail-list">
          {selectedBranch.items.map(([label, value]) => (
            <div key={label}>
              <strong>{label}</strong>
              <span>{value}</span>
            </div>
          ))}
        </div>
        <div className="v3-inspector-actions">
          {activeBranch === "source" ? (
            <button
              type="button"
              className="v3-secondary-button"
              onClick={() => onTab("sources")}
            >
              Explorer les sources →
            </button>
          ) : null}
          {activeBranch === "variants" ? (
            <button
              type="button"
              className="v3-secondary-button"
              onClick={() => onTab("variants")}
            >
              Comparer les variantes →
            </button>
          ) : null}
          {activeBranch === "method" ? (
            <button
              type="button"
              className="v3-secondary-button"
              onClick={() => onTab("production")}
            >
              Voir les assets →
            </button>
          ) : null}
          {activeBranch === "next" ? (
            <button
              type="button"
              className="v3-primary-button"
              onClick={() => onTab("production")}
            >
              Préparer dans V2 →
            </button>
          ) : null}
        </div>
      </aside>
    </div>
  );
}

function MapNode({
  node,
  active,
  onClick,
}: {
  node: {
    key: BranchKey;
    className: string;
    step: string;
    title: string;
    copy: string;
  };
  active: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className={`v3-map-node ${node.className} ${active ? "active" : ""}`}
      aria-pressed={active}
      onClick={onClick}
    >
      <span>{node.step}</span>
      <strong>{node.title}</strong>
      <small>{node.copy}</small>
    </button>
  );
}

function ThoughtsView({
  state,
  draft,
  setDraft,
  onAdd,
}: {
  state: V3State;
  draft: string;
  setDraft: (value: string) => void;
  onAdd: (event: FormEvent<HTMLFormElement>) => void;
}) {
  return (
    <div className="v3-workspace-grid">
      <section className="v3-content-panel">
        <div className="v3-panel-heading">
          <div>
            <p className="v3-eyebrow">CAPTURE LIBRE</p>
            <h2>Déposer une pensée avant de la classer.</h2>
          </div>
          <span className="v3-source-badge">Aucun classement obligatoire</span>
        </div>
        <form className="v3-capture-form" onSubmit={onAdd}>
          <label htmlFor="v3-thought-input">Nouvelle pensée</label>
          <textarea
            id="v3-thought-input"
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            placeholder="Ex. Ce qui m’a retenu dans cette vidéo…"
            rows={5}
          />
          <div>
            <small>
              La formulation originale est conservée. Tu pourras ajouter la
              source, la niche et les variantes ensuite.
            </small>
            <button type="submit" className="v3-primary-button">
              Ajouter à l’arbre
            </button>
          </div>
        </form>
      </section>
      <aside className="v3-side-panel">
        <p className="v3-eyebrow">PENSÉES ENREGISTRÉES</p>
        <h2>
          {state.thoughts.length} pensée{state.thoughts.length > 1 ? "s" : ""}
        </h2>
        <div className="v3-thought-list">
          {state.thoughts.map((thought) => (
            <article key={thought.id}>
              <span>{thought.createdAt}</span>
              <p>{thought.text}</p>
              <small>À organiser · idée active</small>
            </article>
          ))}
        </div>
      </aside>
    </div>
  );
}

function SourcesView({
  state,
  selectedSource,
  selectedSourceId,
  setSelectedSourceId,
  draft,
  setDraft,
  onAdd,
}: {
  state: V3State;
  selectedSource?: Source;
  selectedSourceId: string;
  setSelectedSourceId: (id: string) => void;
  draft: { title: string; platform: string; channel: string; url: string };
  setDraft: (draft: {
    title: string;
    platform: string;
    channel: string;
    url: string;
  }) => void;
  onAdd: (event: FormEvent<HTMLFormElement>) => void;
}) {
  return (
    <div className="v3-sources-layout">
      <section className="v3-source-list">
        <div className="v3-panel-heading">
          <div>
            <p className="v3-eyebrow">CONTENUS ÉTUDIÉS</p>
            <h2>Les sources qui ont déclenché la pensée.</h2>
          </div>
          <span className="v3-source-badge">Références, pas assets</span>
        </div>
        {state.sources.map((source) => (
          <button
            key={source.id}
            type="button"
            className={`v3-source-row ${selectedSourceId === source.id ? "active" : ""}`}
            onClick={() => setSelectedSourceId(source.id)}
          >
            {source.image ? (
              <Image src={source.image} width={96} height={54} unoptimized alt="" />
            ) : (
              <span className="v3-source-placeholder" aria-hidden="true">
                ◈
              </span>
            )}
            <span>
              <strong>{source.title}</strong>
              <small>
                {source.platform} · {source.channel}
              </small>
            </span>
            <em>{source.status}</em>
          </button>
        ))}
      </section>
      <aside className="v3-source-inspector">
        <p className="v3-eyebrow">FICHE SOURCE</p>
        {selectedSource ? (
          <>
            <h2>{selectedSource.title}</h2>
            <div className="v3-source-meta">
              <span>{selectedSource.platform}</span>
              <span>{selectedSource.channel}</span>
              <strong>{selectedSource.status}</strong>
            </div>
            <p>{selectedSource.note}</p>
            <div className="v3-observation-block">
              <strong>Relation avec l’idée</strong>
              <span>inspire · progression visuelle et sensation de visite</span>
            </div>
            <div className="v3-observation-block">
              <strong>Chaîne source</strong>
              <span>
                {selectedSource.channel === "Compte non identifié"
                  ? "À retrouver · l’idée reste utilisable"
                  : "À examiner sur un échantillon de contenus"}
              </span>
            </div>
            {selectedSource.url ? (
              <a
                className="v3-secondary-button"
                href={selectedSource.url}
                target="_blank"
                rel="noreferrer"
              >
                Ouvrir la source ↗
              </a>
            ) : (
              <span className="v3-inline-warning">
                URL non conservée · source partielle
              </span>
            )}
          </>
        ) : (
          <p>Aucune source sélectionnée.</p>
        )}
        <form className="v3-add-source-form" onSubmit={onAdd}>
          <p className="v3-eyebrow">AJOUTER UNE SOURCE</p>
          <input
            value={draft.title}
            onChange={(event) =>
              setDraft({ ...draft, title: event.target.value })
            }
            placeholder="Titre ou description"
            required
          />
          <div className="v3-form-row">
            <select
              value={draft.platform}
              onChange={(event) =>
                setDraft({ ...draft, platform: event.target.value })
              }
            >
              <option>YouTube</option>
              <option>TikTok</option>
              <option>Instagram</option>
              <option>Autre réseau</option>
            </select>
            <input
              value={draft.channel}
              onChange={(event) =>
                setDraft({ ...draft, channel: event.target.value })
              }
              placeholder="Compte ou chaîne"
            />
          </div>
          <input
            type="url"
            value={draft.url}
            onChange={(event) =>
              setDraft({ ...draft, url: event.target.value })
            }
            placeholder="URL facultative"
          />
          <button className="v3-secondary-button" type="submit">
            + Relier à l’idée
          </button>
        </form>
      </aside>
    </div>
  );
}

function ChannelsView({
  source,
  state,
  onOpenSources,
}: {
  source?: Source;
  state: V3State;
  onOpenSources: () => void;
}) {
  const unknown = !source || source.channel === "Compte non identifié";
  return (
    <div className="v3-channel-layout">
      <section className="v3-channel-main">
        <div className="v3-panel-heading">
          <div>
            <p className="v3-eyebrow">EXPLORATION DE CHAÎNE</p>
            <h2>{unknown ? "Compte source à identifier" : source.channel}</h2>
            <p>Idée travaillée : {state.ideaTitle}</p>
          </div>
          <span className="v3-source-badge">
            {unknown ? "Source partielle" : "À documenter"}
          </span>
        </div>
        <div className="v3-channel-state">
          <span className="v3-state-icon">◎</span>
          <div>
            <strong>
              {unknown
                ? "La chaîne n’est pas encore connue."
                : "La chaîne doit être examinée sur un échantillon."}
            </strong>
            <p>
              {unknown
                ? "La V3 conserve la vidéo et l’inspiration sans inventer le compte. Tu peux l’identifier plus tard avec une URL."
                : "Quelques contenus examinés permettront d’expliquer son intérêt pour cette idée."}
            </p>
          </div>
        </div>
        <div className="v3-channel-criteria">
          <div>
            <strong>Cohérence avec l’idée</strong>
            <span>À documenter</span>
          </div>
          <div>
            <strong>Répétition d’un mécanisme</strong>
            <span>À documenter</span>
          </div>
          <div>
            <strong>Utilité pour ma chaîne</strong>
            <span>À documenter</span>
          </div>
        </div>
        <div className="v3-channel-actions">
          <button
            className="v3-primary-button"
            type="button"
            onClick={onOpenSources}
          >
            Ajouter un contenu à examiner
          </button>
          <button
            className="v3-secondary-button"
            type="button"
            onClick={onOpenSources}
          >
            Retrouver la source
          </button>
        </div>
      </section>
      <aside className="v3-channel-side">
        <p className="v3-eyebrow">SYNTHÈSE ARGUMENTÉE</p>
        <h2>Pas encore de verdict.</h2>
        <p>
          La V3 ne déclare pas une chaîne intéressante sur la base d’une seule
          vidéo. Elle attend un échantillon, des observations et une raison liée
          à ton idée.
        </p>
        <div className="v3-channel-sample">
          <span>Contenus examinés</span>
          <strong>0</strong>
          <small>
            Ajoute d’autres publications de ce compte quand il sera identifié.
          </small>
        </div>
      </aside>
    </div>
  );
}

function VariantsView({
  state,
  selectedVariant,
  onChoose,
}: {
  state: V3State;
  selectedVariant?: Variant;
  onChoose: (id: string) => void;
}) {
  return (
    <div className="v3-variants-view">
      <div className="v3-panel-heading">
        <div>
          <p className="v3-eyebrow">LABORATOIRE DE TRANSFORMATION</p>
          <h2>Une idée, plusieurs directions originales.</h2>
          <p>
            Chaque variante explique son écart avec la source et son effort de
            réalisation.
          </p>
        </div>
        <span className="v3-source-badge">
          {selectedVariant?.title || "À choisir"} sélectionnée
        </span>
      </div>
      <div className="v3-variant-grid">
        {state.variants.map((variant) => (
          <article
            className={`v3-variant-card ${variant.selected ? "selected" : ""}`}
            key={variant.id}
          >
            <div className="v3-variant-top">
              <span>{variant.selected ? "CHOISIE" : "À EXPLORER"}</span>
              <strong>{variant.effort}</strong>
            </div>
            <h3>{variant.title}</h3>
            <p>{variant.angle}</p>
            <dl>
              <div>
                <dt>Public</dt>
                <dd>{variant.audience}</dd>
              </div>
              <div>
                <dt>Écart original</dt>
                <dd>{variant.difference}</dd>
              </div>
            </dl>
            <button
              type="button"
              className={
                variant.selected ? "v3-primary-button" : "v3-secondary-button"
              }
              onClick={() => onChoose(variant.id)}
            >
              {variant.selected ? "Variante active" : "Choisir cette variante"}
            </button>
          </article>
        ))}
      </div>
      <div className="v3-variant-footer">
        <strong>Question à tester</strong>
        <span>
          La révélation finale aide-t-elle vraiment à suivre les étapes, ou
          est-ce la présence humaine qui porte principalement l’intérêt ?
        </span>
      </div>
    </div>
  );
}

function ProductionView({
  assets,
  projectId,
  selectedAsset,
  selectedAssetId,
  onAsset,
  selectedVariant,
  onCopy,
  onExport,
  onNavigate,
}: {
  assets: ProductionAsset[];
  projectId?: string;
  selectedAsset?: ProductionAsset;
  selectedAssetId: string;
  onAsset: (id: string) => void;
  selectedVariant?: Variant;
  onCopy: () => void;
  onExport: (format: "json" | "md") => void;
  onNavigate?: (next: Partial<StudioRoute>) => void;
}) {
  return (
    <div className="v3-production-view">
      <div className="v3-panel-heading">
        <div>
          <p className="v3-eyebrow">PASSAGE VERS V2</p>
          <h2>{selectedVariant?.title || "Variante à choisir"}</h2>
          <p>
            Images originales, prompts détaillés et méthode de production
            rattachés à la branche.
          </p>
        </div>
        <div className="v3-production-actions">
          <button
            className="v3-secondary-button"
            type="button"
            onClick={() => onExport("md")}
          >
            Exporter .md
          </button>
          <button
            className="v3-secondary-button"
            type="button"
            onClick={() => onExport("json")}
          >
            Exporter .json
          </button>
          {onNavigate ? (
            <button
              className="v3-primary-button"
              type="button"
              onClick={() => onNavigate({ environment: "production", projectId: projectId || undefined })}
            >
              Ouvrir Production →
            </button>
          ) : (
            <a
              className="v3-primary-button"
              href={projectId ? `/v2?projectId=${projectId}` : "/v2"}
            >
              Ouvrir V2 →
            </a>
          )}
        </div>
      </div>
      <div className="v3-production-layout">
        <section className="v3-asset-list">
          <p className="v3-eyebrow">IMAGES DU PROJET LIÉ</p>
          {assets.map((asset) => (
            <button
              type="button"
              key={asset.id}
              className={`v3-asset-row ${selectedAssetId === asset.id ? "active" : ""}`}
              onClick={() => onAsset(asset.id)}
            >
              <Image src={asset.src} width={96} height={54} unoptimized alt="" />
              <span>
                <strong>
                  {asset.fileName.replace(".webp", "").replaceAll("_", " ")}
                </strong>
                <small>
                  {asset.sceneId} · {asset.status}
                </small>
              </span>
              <em>
                {asset.version === "video-v2-detailed-transition"
                  ? "prompt détaillé"
                  : asset.version}
              </em>
            </button>
          ))}
        </section>
        <section className="v3-asset-inspector">
          {selectedAsset ? (
            <>
              <div className="v3-asset-preview">
                <Image
                  src={selectedAsset.src}
                  width={720}
                  height={405}
                  unoptimized
                  alt={`Aperçu de ${selectedAsset.fileName}`}
                />
              </div>
              <div className="v3-asset-heading">
                <div>
                  <p className="v3-eyebrow">
                    {selectedAsset.sceneId.toUpperCase()} ·{" "}
                    {selectedAsset.generator}
                  </p>
                  <h3>{selectedAsset.fileName}</h3>
                </div>
                <span>{selectedAsset.status}</span>
              </div>
              <p className="v3-asset-reference">
                Référence : {selectedAsset.referenceAssetId} ·{" "}
                {selectedAsset.promptType} · version {selectedAsset.version}
              </p>
              <div className="v3-prompt-box">
                <div>
                  <strong>Prompt vidéo associé</strong>
                  <button
                    type="button"
                    className="v3-secondary-button"
                    onClick={onCopy}
                  >
                    Copier le prompt
                  </button>
                </div>
                <pre>{selectedAsset.prompt}</pre>
              </div>
              <div className="v3-asset-downloads">
                <a
                  className="v3-secondary-button"
                  href={selectedAsset.src}
                  download={selectedAsset.fileName}
                >
                  Télécharger l’image
                </a>
                <button
                  type="button"
                  className="v3-secondary-button"
                  onClick={() => onExport("md")}
                >
                  Télécharger la fiche
                </button>
              </div>
            </>
          ) : (
            <p>
              Aucune image dans ce projet. Transfère la variante puis importe
              les images depuis le Deck.
            </p>
          )}
        </section>
      </div>
    </div>
  );
}

function buildMarkdownExport(state: V3State): string {
  return `# ${state.ideaTitle}\n\n## Pensée et intention\n\n${state.thoughts.map((thought) => `- ${thought.text}`).join("\n")}\n\n## Contexte\n\n- Question : ${state.ideaQuestion}\n- Niche : ${state.niche}\n- Public : ${state.audience}\n- Chaîne de destination : ${state.destination}\n\n## Sources\n\n${state.sources.map((source) => `- ${source.title} — ${source.platform} — ${source.channel} — ${source.status}${source.url ? ` — ${source.url}` : ""}`).join("\n")}\n\n## Observations\n\n${state.observations.map((item) => `- ${item}`).join("\n")}\n\n## Hypothèses\n\n${state.hypotheses.map((item) => `- ${item}`).join("\n")}\n\n## Variantes\n\n${state.variants.map((variant) => `- ${variant.title}${variant.selected ? " — sélectionnée" : ""} : ${variant.angle} (${variant.effort})`).join("\n")}\n`;
}
