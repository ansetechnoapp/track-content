"use client";
import { useSearchParams } from "next/navigation";
import Image from "next/image";
import { useState } from "react";
import type {
  ContentProductionProject,
  ProductionScene,
  ProductionAsset,
} from "../domain/content-production";
import {
  acceptedClip,
  attemptIsCurrent,
  latestReview,
  productionProgress,
  type GenerationAttempt,
  type ProductionMedia,
} from "../domain/production-workflow";
import {
  productionWorkspace,
  useProductionWorkspace,
  downloadTextFile,
} from "../features/production/workspace-store";
import ProductionSyncStatus from "./production-sync-status";
import ProductionRecovery from "./production-recovery";
import type { StudioRoute } from "../features/studio/studio-session";
import { StudioContextBarSurface } from "./studio-context-bar";

type View = "cockpit" | "matrix" | "validation" | "matrice";
const fileUrl = (p: ContentProductionProject, id: string) =>
  `/api/content-production/projects/${p.projectId}/media/${id}`;
async function answer(response: Response) {
  const body = (await response.json()) as {
    project: ContentProductionProject;
    error?: string;
  };
  if (!response.ok) throw new Error(body.error || "Action impossible.");
  return body;
}
export default function DolaOperationsDeck({
  view = "cockpit",
  embedded = false,
  projectId: controlledProjectId = "",
  onNavigate,
  showSyncStatus = !embedded,
}: {
  view?: View;
  embedded?: boolean;
  projectId?: string;
  onNavigate?: (next: Partial<StudioRoute>) => void;
  showSyncStatus?: boolean;
}) {
  const workspace = useProductionWorkspace();
  const search = useSearchParams();
  const [chosenProjectId, setProjectId] = useState("");
  const projectId = controlledProjectId || chosenProjectId || search.get("projectId") || "";
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [partial, setPartial] = useState(false);
  const [backup, setBackup] = useState<File | null>(null);
  const project = projectId
    ? workspace.projects.find((p) => p.projectId === projectId)
    : workspace.projects.find((p) => !p.archivedAt);
  async function run(action: () => Promise<void>) {
    setBusy(true);
    setNotice("");
    try {
      await action();
    } catch (error) {
      setNotice(error instanceof Error ? error.message : "Action impossible.");
    } finally {
      setBusy(false);
    }
  }
  async function archive(mode: "backup" | "capcut") {
    if (!project) return;
    await productionWorkspace.flushDocument("project", project.projectId);
    const current = productionWorkspace
      .get()
      .projects.find((p) => p.projectId === project.projectId)!;
    const response = await fetch(
      `/api/content-production/projects/${project.projectId}/archive`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          mode,
          partial,
          expectedRevision: current.revision,
        }),
      },
    );
    if (!response.ok) {
      await answer(response);
      return;
    }
    const blob = await response.blob(),
      url = URL.createObjectURL(blob),
      a = document.createElement("a");
    a.href = url;
    a.download = `${project.projectId}-${mode === "backup" ? "sauvegarde" : "capcut"}.zip`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    await productionWorkspace.refresh();
    setNotice(
      mode === "backup"
        ? "Sauvegarde complète téléchargée. Garde une copie hors de cette machine."
        : "Pack CapCut téléchargé. Le montage reste manuel dans CapCut.",
    );
  }
  async function restore() {
    if (!backup) return;
    const body = await answer(
      await fetch("/api/content-production/restore", {
        method: "POST",
        body: backup,
      }),
    );
    productionWorkspace.acceptProject(body.project);
    await productionWorkspace.refresh();
    if (onNavigate) onNavigate({ environment: "operations", projectId: body.project.projectId });
    else setProjectId(body.project.projectId);
    setBackup(null);
    setNotice(
      "Sauvegarde restaurée dans un nouveau projet. Aucun projet existant n’a été remplacé.",
    );
  }
  return (
    <main className={`live-deck ${embedded ? "live-deck-embedded" : ""}`}>
      <header className="live-deck-header">
        <div>
          <p>PRODUCTION · REGISTRE COMMUN</p>
          <h2>AI Operations Deck</h2>
          <span>
            Préparer, générer manuellement, importer, comparer et apprendre.
          </span>
        </div>
      </header>
      {showSyncStatus ? <ProductionSyncStatus /> : null}
      {!project ? (
        <p>
          Ouvre ou crée un projet depuis {onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "production" })}>le Studio</button> : <a href="/v2">le Studio</a>}.
        </p>
      ) : (
        <>
          {embedded ? (
            <StudioContextBarSurface surface="operations">
              <span className="studio-contextbar-label"><small>OPÉRATIONS</small><strong>{project.origin?.title || "Aucune idée reliée"}</strong></span>
              {onNavigate ? <button type="button" className="studio-contextbar-action studio-contextbar-quiet" onClick={() => onNavigate({ environment: "production", projectId: project.projectId })}>← Production</button> : null}
              {project.origin ? (
                onNavigate ? <button type="button" className="studio-contextbar-action" onClick={() => onNavigate({ environment: "idea", projectId: project.projectId, ideaId: project.origin?.ideaId || "" })}>Idée d’origine →</button> : null
              ) : (
                onNavigate ? <button type="button" className="studio-contextbar-action" onClick={() => onNavigate({ environment: "idea", projectId: project.projectId })}>Relier une idée</button> : null
              )}
              <div className="studio-contextbar-tabs studio-contextbar-grow" aria-label="Vues des opérations">
                {(["cockpit", "matrix", "validation"] as const).map((id) => <button key={id} type="button" className={view === id ? "active" : ""} onClick={() => onNavigate?.({ environment: "operations", projectId: project.projectId, view: id })}>{id === "cockpit" ? "Cockpit" : id === "matrix" ? "Matrice" : "Validation"}</button>)}
              </div>
              <details className="studio-contextbar-menu">
                <summary className="studio-contextbar-action">Exporter ▾</summary>
                <div className="studio-contextbar-menu-panel">
                  <button type="button" className="studio-contextbar-menu-action" disabled={busy} onClick={() => void run(() => archive("capcut"))}>Pack CapCut</button>
                  <button type="button" className="studio-contextbar-menu-action" disabled={busy} onClick={() => void run(() => archive("backup"))}>Sauvegarde ZIP</button>
                </div>
              </details>
            </StudioContextBarSurface>
          ) : null}
          <div className={`live-project-bar ${embedded ? "live-project-bar-embedded" : ""}`}>
            {!embedded ? <label>
              Projet actif
              <select
                aria-label="Projet actif du Deck"
                value={project.projectId}
                onChange={(e) => {
                  setProjectId(e.target.value);
                  window.history.replaceState(
                    null,
                    "",
                    `${window.location.pathname}?projectId=${e.target.value}`,
                  );
                }}
              >
                {workspace.projects.map((p) => (
                  <option key={p.projectId} value={p.projectId}>
                    {p.title}
                    {p.archivedAt ? " · archivé" : ""}
                  </option>
                ))}
              </select>
            </label> : <span className="live-project-context">Projet actif · {project.title}</span>}
            {onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "production", projectId: project.projectId })}>
              ← Brief, prompts et étapes
            </button> : <a href={`/v2?projectId=${project.projectId}`}>← Brief, prompts et étapes</a>}
            {project.origin ? (
              onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "idea", projectId: project.projectId, ideaId: project.origin?.ideaId || "" })}>
                Idée d’origine →
              </button> : <a href={`/v3?ideaId=${project.origin.ideaId}`}>Idée d’origine →</a>
            ) : (
              onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "idea", projectId: project.projectId })}>Relier une idée</button> : <a href="/v3">Relier une idée</a>
            )}
            <small>Révision {project.revision}</small>
          </div>
          <nav className="live-tabs" aria-label="Vues de production">
            {(
              [
                ["cockpit", "/v2/dola", "Cockpit"],
                ["matrix", "/v2/dola/matrice", "Matrice"],
                ["validation", "/v2/dola/validation", "Validation"],
              ] as const
            ).map(([id, url, label]) => (
                onNavigate ? <button
                  key={id}
                  aria-current={view === id ? "page" : undefined}
                  type="button"
                  onClick={() => onNavigate({ environment: "operations", projectId: project.projectId, view: id === "matrix" ? "matrix" : id })}
                >
                  {label}
                </button> : <a key={id} aria-current={view === id ? "page" : undefined} href={`${url}?projectId=${project.projectId}`}>{label}</a>
            ))}
          </nav>
          <ProductionPanel
            key={project.projectId}
            project={project}
            view={view}
            busy={busy}
            run={run}
            notify={setNotice}
          />
          <section className="live-card">
            <h2>CapCut et sauvegardes</h2>
            <p>
              Les exports vérifient la présence et l’empreinte des fichiers.
              Aucun rendu, abonnement ou paiement automatique.
            </p>
            <label className="live-check">
              <input
                type="checkbox"
                checked={partial}
                onChange={(e) => setPartial(e.target.checked)}
              />{" "}
              Autoriser un pack partiel des clips acceptés (essai de montage)
            </label>
            <div className="live-actions">
              <button
                disabled={busy}
                onClick={() => void run(() => archive("capcut"))}
              >
                Télécharger le pack CapCut
              </button>
              <button
                disabled={busy}
                onClick={() => void run(() => archive("backup"))}
              >
                Sauvegarde complète · ZIP
              </button>
            </div>
            <p>
              La base D1 locale et les fichiers locaux ne sont pas une
              sauvegarde hors machine. Le ZIP inclut les médias importés, les
              images du projet, les prompts, l’historique et l’idée liée.
              Limites : 256 Mo par fichier, 512 Mo par archive.
            </p>
            <details>
              <summary>Restaurer une sauvegarde complète</summary>
              <p>
                La restauration crée une copie distincte ; elle ne remplace
                jamais le projet actif. Seuls les ZIP produits par cette
                interface sont acceptés.
              </p>
              <label>
                Archive ZIP
                <input
                  aria-label="Sauvegarde ZIP à restaurer"
                  type="file"
                  accept=".zip"
                  onChange={(e) => setBackup(e.target.files?.[0] ?? null)}
                />
              </label>
              <button
                disabled={busy || !backup}
                onClick={() => void run(restore)}
              >
                Restaurer dans un nouveau projet
              </button>
            </details>
          </section>
        </>
      )}
      {project ? (
        <ProductionRecovery
          key={project.projectId}
          projectId={project.projectId}
        />
      ) : null}
      <p className="live-notice" role="status">
        {busy ? "Opération en cours…" : notice}
      </p>
      <footer>
        0 € · fichiers conservés sur cette machine · génération déclarée
        manuellement · montage dans CapCut
      </footer>
    </main>
  );
}

function ProductionPanel({
  project,
  view,
  busy,
  run,
  notify,
}: {
  project: ContentProductionProject;
  view: View;
  busy: boolean;
  run: (fn: () => Promise<void>) => Promise<void>;
  notify: (text: string) => void;
}) {
  const progress = productionProgress(project);
  const [sceneId, setSceneId] = useState(project.scenes[0]?.id ?? "");
  const [observation, setObservation] = useState(""),
    [conclusion, setConclusion] = useState(""),
    [nextAction, setNextAction] = useState("");
  const scene =
    project.scenes.find((s) => s.id === sceneId) ?? project.scenes[0];
  function update(patch: Partial<ContentProductionProject>) {
    productionWorkspace.setProjects((all) =>
      all.map((p) =>
        p.projectId === project.projectId ? { ...p, ...patch } : p,
      ),
    );
  }
  async function upload(
    file: File,
    kind: "image" | "clip" | "final",
    attemptId?: string,
    targetSceneId?: string,
  ) {
    await productionWorkspace.flushDocument("project", project.projectId);
    const current = productionWorkspace
      .get()
      .projects.find((p) => p.projectId === project.projectId)!;
    const params = new URLSearchParams({
      id: crypto.randomUUID(),
      kind,
      revision: String(current.revision),
      ...(attemptId ? { attemptId } : {}),
      ...(targetSceneId ? { sceneId: targetSceneId } : {}),
    });
    const body = await answer(
      await fetch(
        `/api/content-production/projects/${project.projectId}/media?${params}`,
        {
          method: "POST",
          headers: { "X-File-Name": encodeURIComponent(file.name) },
          body: file,
        },
      ),
    );
    productionWorkspace.acceptProject(body.project);
    notify(
      "Fichier importé, contrôlé et relié au projet. Il reste à le valider humainement.",
    );
  }
  async function command(data: Record<string, unknown>) {
    await productionWorkspace.command(project.projectId, data);
  }
  return (
    <>
      <div className="live-metrics">
        <Metric label="scènes" value={progress.scenes} />
        <Metric label="essais préparés" value={progress.attempts} />
        <Metric label="clips importés" value={progress.imported} />
        <Metric
          label="scènes avec clip accepté"
          value={`${progress.accepted}/${progress.scenes}`}
        />
        <Metric label="essais sur anciennes entrées" value={progress.stale} />
      </div>
      <p className="live-boundary">
        Les fournisseurs sont des étapes externes manuelles. Aucun état de
        connexion ou quota n’est présumé. Vérifie l’accès gratuit avant chaque
        essai ; si un paiement est demandé, arrête.
      </p>
      {view === "matrix" || view === "matrice" ? (
        <section className="live-card live-table-scroll">
          <h2>Matrice de production</h2>
          <table>
            <thead>
              <tr>
                <th>Scène</th>
                <th>Images</th>
                <th>Essais</th>
                <th>Clips importés</th>
                <th>Clip accepté actuel</th>
              </tr>
            </thead>
            <tbody>
              {project.scenes
                .slice()
                .sort((a, b) => a.order - b.order)
                .map((s) => (
                  <tr key={s.id}>
                    <th>
                      <button onClick={() => setSceneId(s.id)}>
                        {s.order}. {s.title}
                      </button>
                    </th>
                    <td>
                      {project.assets.filter((a) => a.sceneId === s.id).length}
                    </td>
                    <td>
                      {
                        project.workflow.attempts.filter(
                          (a) => a.sceneId === s.id,
                        ).length
                      }
                    </td>
                    <td>
                      {
                        project.workflow.media.filter((m) =>
                          project.workflow.attempts.some(
                            (a) => a.id === m.attemptId && a.sceneId === s.id,
                          ),
                        ).length
                      }
                    </td>
                    <td>
                      {acceptedClip(project, s.id)?.fileName ??
                        "À produire ou à revoir"}
                    </td>
                  </tr>
                ))}
            </tbody>
          </table>
        </section>
      ) : null}
      <div className="live-scene-layout">
        <aside className="live-card live-scene-nav">
          <h2>Scènes</h2>
          {project.scenes
            .slice()
            .sort((a, b) => a.order - b.order)
            .map((s) => (
              <button
                key={s.id}
                aria-pressed={scene?.id === s.id}
                onClick={() => setSceneId(s.id)}
              >
                <strong>
                  {s.order}. {s.title}
                </strong>
                <small>
                  {acceptedClip(project, s.id)
                    ? "Clip accepté"
                    : "À produire / vérifier"}
                </small>
              </button>
            ))}
          <button
            disabled={busy}
            onClick={() => {
              const s: ProductionScene = {
                id: crypto.randomUUID(),
                title: "Nouvelle scène",
                order: Math.max(0, ...project.scenes.map((s) => s.order)) + 1,
                function: "",
                visual: "",
                duration: "5 secondes",
              };
              update({ scenes: [...project.scenes, s] });
              setSceneId(s.id);
            }}
          >
            + Ajouter une scène
          </button>
        </aside>
        {scene ? (
          <ScenePanel
            key={scene.id}
            project={project}
            scene={scene}
            view={view}
            busy={busy}
            update={update}
            command={command}
            run={run}
            upload={upload}
          />
        ) : (
          <section className="live-card">
            <h2>Le projet n’a pas encore de scène.</h2>
            <p>
              Ajoute la première scène puis importe son image originale et
              rédige son prompt détaillé.
            </p>
          </section>
        )}
      </div>
      <section className="live-card">
        <h2>Retour d’expérience → arbre de pensée</h2>
        <p>Ces observations sont visibles depuis l’idée liée, sans recopie.</p>
        <div className="live-fields">
          <label>
            Observation concrète
            <textarea
              value={observation}
              onChange={(e) => setObservation(e.target.value)}
            />
          </label>
          <label>
            Ce que j’en conclus
            <textarea
              value={conclusion}
              onChange={(e) => setConclusion(e.target.value)}
            />
          </label>
          <label>
            Prochain test
            <textarea
              value={nextAction}
              onChange={(e) => setNextAction(e.target.value)}
            />
          </label>
        </div>
        <button
          disabled={busy || !observation.trim()}
          onClick={() =>
            void run(async () => {
              await command({
                type: "learning",
                observation,
                conclusion,
                nextAction,
              });
              setObservation("");
              setConclusion("");
              setNextAction("");
              notify("Retour d’expérience enregistré.");
            })
          }
        >
          Enregistrer l’apprentissage
        </button>
        {[...project.workflow.learnings].reverse().map((l) => (
          <article className="live-learning" key={l.id}>
            <time>{new Date(l.createdAt).toLocaleString("fr-FR")}</time>
            <p>{l.observation}</p>
            <p>{l.conclusion}</p>
            <p>Suite : {l.nextAction || "À définir"}</p>
          </article>
        ))}
      </section>
      <section className="live-card">
        <h2>Fichier final issu de CapCut</h2>
        <p>
          Après le montage manuel, importe l’export final. La validation qualité
          et l’URL de publication se renseignent dans le Studio.
        </p>
        <Upload
          label="Importer le fichier final"
          accept="video/mp4,video/webm,video/quicktime"
          busy={busy}
          action={(f) => run(() => upload(f, "final"))}
        />
        {project.workflow.finalMediaId ? (
          <>
            <video
              controls
              preload="metadata"
              src={fileUrl(project, project.workflow.finalMediaId)}
            >
              <track kind="captions" />
            </video>
            <a
              href={
                fileUrl(project, project.workflow.finalMediaId) + "?download=1"
              }
            >
              Télécharger le fichier final
            </a>
          </>
        ) : (
          <p>Aucun montage final importé.</p>
        )}
      </section>
      <details className="live-card">
        <summary>
          Journal de production · {project.workflow.events.length} événements
        </summary>
        <ol>
          {[...project.workflow.events].reverse().map((e) => (
            <li key={e.id}>
              <time>{new Date(e.createdAt).toLocaleString("fr-FR")}</time> ·{" "}
              {e.detail}
            </li>
          ))}
        </ol>
      </details>
    </>
  );
}

function ScenePanel({
  project,
  scene,
  view,
  busy,
  update,
  command,
  run,
  upload,
}: {
  project: ContentProductionProject;
  scene: ProductionScene;
  view: View;
  busy: boolean;
  update: (p: Partial<ContentProductionProject>) => void;
  command: (d: Record<string, unknown>) => Promise<void>;
  run: (fn: () => Promise<void>) => Promise<void>;
  upload: (
    f: File,
    k: "image" | "clip" | "final",
    a?: string,
    s?: string,
  ) => Promise<void>;
}) {
  const [assetId, setAssetId] = useState(""),
    [provider, setProvider] = useState("Pika"),
    [sessionLabel, setSessionLabel] = useState("");
  const assets = project.assets.filter((a) => a.sceneId === scene.id),
    asset = assets.find((a) => a.id === assetId) ?? assets.at(-1);
  const attempts = project.workflow.attempts.filter(
    (a) => a.sceneId === scene.id,
  );
  const clips = project.workflow.media.filter(
    (m) => m.kind === "clip" && attempts.some((a) => a.id === m.attemptId),
  );
  const [leftId, setLeftId] = useState(""),
    [rightId, setRightId] = useState("");
  const left = clips.find((m) => m.id === leftId) ?? clips.at(-1),
    right =
      clips.find((m) => m.id === rightId) ??
      clips.filter((m) => m.id !== left?.id).at(-1);
  function assetUpdate(patch: Partial<ProductionAsset>) {
    if (asset)
      update({
        assets: project.assets.map((a) =>
          a.id === asset.id
            ? { ...a, ...patch, status: patch.status ?? "à vérifier" }
            : a,
        ),
      });
  }
  function sceneUpdate(patch: Partial<ProductionScene>) {
    update({
      scenes: project.scenes.map((s) =>
        s.id === scene.id ? { ...s, ...patch } : s,
      ),
    });
  }
  return (
    <section className="live-card live-scene-panel">
      <div className="live-section-heading">
        <h2>
          {scene.order}. {scene.title}
        </h2>
        <span>
          {acceptedClip(project, scene.id)
            ? "Un clip actuel est accepté"
            : "Validation à compléter"}
        </span>
      </div>
      <details className="production-editor">
        <summary>Modifier cette scène</summary>
        <div className="live-fields">
          <label>
            Titre
            <input
              value={scene.title}
              onChange={(e) => sceneUpdate({ title: e.target.value })}
            />
          </label>
          <label>
            Ordre
            <input
              type="number"
              min="1"
              value={scene.order}
              onChange={(e) =>
                sceneUpdate({ order: Math.max(1, Number(e.target.value)) })
              }
            />
          </label>
          <label>
            Durée visée
            <input
              value={scene.duration}
              onChange={(e) => sceneUpdate({ duration: e.target.value })}
            />
          </label>
          <label>
            Fonction narrative
            <textarea
              value={scene.function}
              onChange={(e) => sceneUpdate({ function: e.target.value })}
            />
          </label>
          <label>
            Description visuelle
            <textarea
              value={scene.visual}
              onChange={(e) => sceneUpdate({ visual: e.target.value })}
            />
          </label>
        </div>
      </details>
      {view !== "validation" ? (
        <>
          <div className="live-source-grid">
            <div>
              {asset ? (
                <Image
                  className="live-source-image"
                  src={asset.src}
                  width={720}
                  height={405}
                  unoptimized
                  alt={asset.fileName}
                />
              ) : (
                <p>Aucune image source.</p>
              )}
              <Upload
                label="Importer une nouvelle image pour cette scène"
                accept="image/png,image/jpeg,image/webp"
                busy={busy}
                action={(f) =>
                  run(() => upload(f, "image", undefined, scene.id))
                }
              />
            </div>
            <div>
              {asset ? (
                <>
                  <label>
                    Image et prompt associés
                    <select
                      value={asset.id}
                      onChange={(e) => setAssetId(e.target.value)}
                    >
                      {assets.map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.fileName} · {a.version}
                        </option>
                      ))}
                    </select>
                  </label>
                  <p>
                    {asset.fileName} · {asset.status}
                  </p>
                  <label>
                    Prompt vidéo précis
                    <textarea
                      className="live-prompt"
                      rows={12}
                      value={asset.prompt}
                      onChange={(e) => assetUpdate({ prompt: e.target.value })}
                    />
                  </label>
                  <small>
                    Décris personnages, positions, vêtements, objets, actions
                    minutées, caméra, raccords et physique. Interdis morphing,
                    déformations, nouveaux objets, texte, logos et rénovations
                    instantanées.
                  </small>
                  <div className="live-fields">
                    <label>
                      Version
                      <input
                        value={asset.version}
                        onChange={(e) =>
                          assetUpdate({ version: e.target.value })
                        }
                      />
                    </label>
                    <label>
                      Provenance / générateur
                      <input
                        value={asset.generator}
                        onChange={(e) =>
                          assetUpdate({ generator: e.target.value })
                        }
                      />
                    </label>
                  </div>
                  <label>
                    Vérification de l’image
                    <select
                      value={asset.status}
                      onChange={(e) =>
                        assetUpdate({
                          status: e.target.value as ProductionAsset["status"],
                        })
                      }
                    >
                      <option>à documenter</option>
                      <option>à vérifier</option>
                      <option>validée</option>
                      <option>rejetée</option>
                    </select>
                  </label>
                  <div className="live-actions">
                    <button
                      onClick={() =>
                        void run(() =>
                          navigator.clipboard.writeText(asset.prompt),
                        )
                      }
                    >
                      Copier le prompt
                    </button>
                    <button
                      onClick={() =>
                        downloadTextFile(
                          `${asset.id}-${asset.version}.txt`,
                          asset.prompt,
                          "text/plain",
                        )
                      }
                    >
                      Télécharger le prompt
                    </button>
                    <a
                      href={
                        asset.src +
                        (asset.src.startsWith("/api/") ? "?download=1" : "")
                      }
                      download={asset.fileName}
                    >
                      Télécharger l’image
                    </a>
                  </div>
                </>
              ) : null}
            </div>
          </div>
          <div className="live-fields">
            <label>
              Fournisseur utilisé manuellement
              <select
                value={provider}
                onChange={(e) => setProvider(e.target.value)}
              >
                <option>Pika</option>
                <option>Google Flow</option>
                <option>Dola</option>
                <option>Runway</option>
                <option>Autre accès gratuit vérifié</option>
              </select>
            </label>
            <label>
              Repère de session (facultatif, aucun mot de passe)
              <input
                value={sessionLabel}
                onChange={(e) => setSessionLabel(e.target.value)}
              />
            </label>
          </div>
          <button
            disabled={busy || !asset || asset.prompt.trim().length < 80}
            onClick={() =>
              void run(() =>
                command({
                  type: "prepare-attempt",
                  sceneId: scene.id,
                  sourceAssetId: asset!.id,
                  provider,
                  sessionLabel,
                }),
              )
            }
          >
            Préparer un nouvel essai avec ces entrées
          </button>
          <div className="live-attempts">
            {[...attempts].reverse().map((a) => (
              <Attempt
                key={a.id}
                attempt={a}
                project={project}
                busy={busy}
                run={run}
                command={command}
                upload={upload}
              />
            ))}
          </div>
        </>
      ) : null}
      <h3>Comparer et valider les clips réels</h3>
      {!clips.length ? (
        <p>
          Pas de clip importé. Prépare un essai dans le cockpit, effectue la
          génération manuellement puis importe le fichier obtenu.
        </p>
      ) : (
        <div className="live-comparison">
          {(
            [
              ["A", left, setLeftId],
              ["B", right, setRightId],
            ] as const
          ).map(([label, media, select]) => (
            <div key={label}>
              <label>
                Comparaison {label}
                <select
                  aria-label={`Clip ${label}`}
                  value={media?.id ?? ""}
                  onChange={(e) => select(e.target.value)}
                >
                  <option value="">Choisir un clip</option>
                  {clips.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.fileName} · {m.id.slice(0, 8)}
                    </option>
                  ))}
                </select>
              </label>
              {media ? (
                <Review
                  key={media.id}
                  project={project}
                  media={media}
                  busy={busy}
                  run={run}
                  command={command}
                />
              ) : (
                <p>Importe un deuxième clip pour comparer.</p>
              )}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
function Attempt({
  attempt: a,
  project,
  busy,
  run,
  command,
  upload,
}: {
  attempt: GenerationAttempt;
  project: ContentProductionProject;
  busy: boolean;
  run: (fn: () => Promise<void>) => Promise<void>;
  command: (d: Record<string, unknown>) => Promise<void>;
  upload: (f: File, k: "image" | "clip" | "final", a?: string) => Promise<void>;
}) {
  const labels = {
    prepared: "Préparé",
    started: "Génération déclarée en cours",
    imported: "Résultat importé",
    failed: "Échec déclaré",
    abandoned: "Abandonné",
  };
  return (
    <article className="live-attempt">
      <strong>
        {a.provider} · {a.sessionLabel || "Session sans repère"} ·{" "}
        {labels[a.state]}
      </strong>
      <small>
        {new Date(a.createdAt).toLocaleString("fr-FR")} · {a.promptVersion} ·
        essai {a.id.slice(0, 8)}
      </small>
      {!attemptIsCurrent(project, a) ? (
        <p className="live-warning">
          Entrées modifiées depuis cet essai. Le fichier historique reste
          consultable mais ne peut plus valider les entrées actuelles.
        </p>
      ) : null}
      <details>
        <summary>Prompt exact envoyé pour cet essai</summary>
        <pre>{a.prompt}</pre>
        <button
          onClick={() =>
            void run(() => navigator.clipboard.writeText(a.prompt))
          }
        >
          Copier ce prompt exact
        </button>
      </details>
      <div className="live-actions">
        {a.state === "prepared" ? (
          <button
            disabled={busy || !attemptIsCurrent(project, a)}
            onClick={() =>
              void run(() =>
                command({
                  type: "attempt-state",
                  attemptId: a.id,
                  state: "started",
                }),
              )
            }
          >
            J’ai lancé la génération manuellement
          </button>
        ) : null}
        {a.state === "started" || a.state === "prepared" ? (
          <button
            disabled={busy}
            onClick={() =>
              void run(() =>
                command({
                  type: "attempt-state",
                  attemptId: a.id,
                  state: "failed",
                }),
              )
            }
          >
            Signaler un échec
          </button>
        ) : null}
      </div>
      <Upload
        label="Importer le clip obtenu pour cet essai"
        accept="video/mp4,video/webm,video/quicktime"
        busy={busy}
        action={(f) => run(() => upload(f, "clip", a.id))}
      />
    </article>
  );
}
function Review({
  project,
  media,
  busy,
  run,
  command,
}: {
  project: ContentProductionProject;
  media: ProductionMedia;
  busy: boolean;
  run: (fn: () => Promise<void>) => Promise<void>;
  command: (d: Record<string, unknown>) => Promise<void>;
}) {
  const [reason, setReason] = useState(""),
    [checks, setChecks] = useState({
      visual: false,
      motion: false,
      rights: false,
      watermark: false,
    });
  const review = latestReview(project, media.id),
    attempt = project.workflow.attempts.find((a) => a.id === media.attemptId)!;
  return (
    <article className="live-review">
      <video controls preload="metadata" src={fileUrl(project, media.id)}>
        <track kind="captions" />
      </video>
      <small>
        {media.width}×{media.height} · {(media.durationMs / 1000).toFixed(1)} s
        · {(media.size / 1024 / 1024).toFixed(1)} Mo
      </small>
      <a href={fileUrl(project, media.id) + "?download=1"}>
        Télécharger {media.fileName}
      </a>
      <p>
        Dernière décision :{" "}
        {review
          ? { accepted: "accepté", rejected: "rejeté", retry: "à refaire" }[
              review.decision
            ]
          : "en attente"}
      </p>
      {review ? <blockquote>{review.reason}</blockquote> : null}
      {!attemptIsCurrent(project, attempt) ? (
        <p className="live-warning">
          Anciennes entrées · prépare un nouvel essai pour la version actuelle.
        </p>
      ) : null}
      {(
        [
          ["visual", "Personnages, objets, décor et cadrage cohérents"],
          ["motion", "Mouvement, rythme et physique vérifiés"],
          ["rights", "Droits et provenance vérifiés"],
          [
            "watermark",
            "Texte, logo et filigrane compatibles avec la diffusion",
          ],
        ] as const
      ).map(([key, label]) => (
        <label className="live-check" key={key}>
          <input
            type="checkbox"
            checked={checks[key]}
            onChange={(e) => setChecks({ ...checks, [key]: e.target.checked })}
          />
          {label}
        </label>
      ))}
      <label>
        Observation motivant la décision
        <textarea value={reason} onChange={(e) => setReason(e.target.value)} />
      </label>
      <div className="live-actions">
        {(
          [
            ["accepted", "Accepter ce clip"],
            ["rejected", "Rejeter"],
            ["retry", "À refaire"],
          ] as const
        ).map(([decision, label]) => (
          <button
            key={decision}
            disabled={
              busy ||
              !reason.trim() ||
              (decision === "accepted" &&
                (!Object.values(checks).every(Boolean) ||
                  !attemptIsCurrent(project, attempt)))
            }
            onClick={() =>
              void run(async () => {
                await command({
                  type: "review-media",
                  mediaId: media.id,
                  decision,
                  reason,
                  checks,
                });
                setReason("");
              })
            }
          >
            {label}
          </button>
        ))}
      </div>
    </article>
  );
}
function Upload({
  label,
  accept,
  busy,
  action,
}: {
  label: string;
  accept: string;
  busy: boolean;
  action: (file: File) => Promise<void>;
}) {
  const [file, setFile] = useState<File | null>(null);
  return (
    <div className="live-upload">
      <label>
        {label}
        <input
          type="file"
          aria-label={label}
          accept={accept}
          disabled={busy}
          onChange={(e) => setFile(e.target.files?.[0] ?? null)}
        />
      </label>
      <button
        disabled={busy || !file}
        onClick={() => {
          if (file) void action(file);
        }}
      >
        Importer le fichier sélectionné
      </button>
    </div>
  );
}
function Metric({ label, value }: { label: string; value: string | number }) {
  return (
    <div>
      <strong>{value}</strong>
      <span>{label}</span>
    </div>
  );
}
