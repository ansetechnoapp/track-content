"use client";

import type { FormEvent } from "react";
import { useEffect, useState } from "react";
import type { ContentIdea } from "../domain/ideas";
import type { RightsStatus, StudioAutomationOwner, StudioPlan, StudioProjectSummary } from "../domain/studio";
import { RIGHTS_STATUS_LABELS } from "../domain/studio";
import { createStudioPlan, getStudioProject, listStudioProjects } from "../features/studio/api-client";
import { studioPlanToMarkdown, studioPlanToManifest } from "../features/studio/production-pack";
import { formatDate, formatDuration } from "../features/tracking/formatters";

const rightsOptions: RightsStatus[] = ["owned", "licensed", "public-domain", "permission-pending", "unknown"];

export default function CreatorStudio({ seed }: { seed?: ContentIdea | null }) {
  const [url, setUrl] = useState("");
  const [rightsStatus, setRightsStatus] = useState<RightsStatus>("unknown");
  const [rightsNote, setRightsNote] = useState("");
  const [niche, setNiche] = useState(() => seed?.keywords[0] || seed?.format || "");
  const [audience, setAudience] = useState(() => seed?.audience || "");
  const [plan, setPlan] = useState<StudioPlan | null>(null);
  const [projects, setProjects] = useState<StudioProjectSummary[]>([]);
  const [projectsLoading, setProjectsLoading] = useState(true);
  const [projectsError, setProjectsError] = useState<string | null>(null);
  const [openingProject, setOpeningProject] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void refreshProjects();
  }, []);

  async function refreshProjects() {
    setProjectsLoading(true);
    try {
      setProjects(await listStudioProjects());
      setProjectsError(null);
    } catch (reason) {
      setProjectsError(reason instanceof Error ? reason.message : "La bibliothèque Studio est indisponible.");
    } finally {
      setProjectsLoading(false);
    }
  }

  async function openProject(projectId: string) {
    setOpeningProject(projectId);
    setError(null);
    try {
      setPlan(await getStudioProject(projectId));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Le projet Studio est indisponible.");
    } finally {
      setOpeningProject(null);
    }
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setLoading(true);
    setError(null);
    try {
      setPlan(await createStudioPlan({
        url,
        rightsStatus,
        rightsNote,
        niche,
        audience,
        ideaContext: seed ? { title: seed.title, angle: seed.angle, promise: seed.promise, format: seed.format } : undefined,
      }));
      void refreshProjects();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "La préparation du projet a échoué.");
    } finally {
      setLoading(false);
    }
  }

  return <section className="studio-space">
    <div className="workspace-heading studio-heading">
      <div>
        <p className="eyebrow">STUDIO DE TRANSFORMATION · 06</p>
        <h1>Partir d’une idée, produire une version vraiment à vous.</h1>
        <p>Le studio transforme une référence publique en brief original, script, storyboard et checklist de production. Il bloque la réutilisation quand les droits ne sont pas documentés.</p>
      </div>
      <span className="workspace-zero">0 € · local d’abord</span>
    </div>

    <div className="studio-rule"><strong>Règle de base</strong><span>Le contenu public sert à comprendre un sujet. Le résultat final doit utiliser des assets autorisés, une expression originale et une validation humaine.</span></div>

    <StudioProjectLibrary projects={projects} loading={projectsLoading} error={projectsError} openingProject={openingProject} onOpen={openProject} />

    {seed ? <div className="studio-seed panel"><p className="eyebrow">ENTRÉE DEPUIS IDÉES</p><strong>{seed.title}</strong><span>{seed.angle}</span><small>Le contexte sera utilisé pour orienter le brief, sans reprendre le titre ou le script d’une source.</small></div> : null}

    <form className="studio-form" onSubmit={submit}>
      <div className="studio-form-main">
        <label htmlFor="studio-source-url">Référence à étudier</label>
        <input id="studio-source-url" type="url" value={url} onChange={(event) => setUrl(event.target.value)} placeholder="https://www.youtube.com/watch?v=…" required />
        <small>Pour le MVP, les métadonnées publiques YouTube sont lues sans télécharger ni republier la vidéo source.</small>
      </div>
      <div className="studio-form-grid">
        <label>Statut des droits
          <select value={rightsStatus} onChange={(event) => setRightsStatus(event.target.value as RightsStatus)}>{rightsOptions.map((option) => <option key={option} value={option}>{RIGHTS_STATUS_LABELS[option]}</option>)}</select>
        </label>
        <label>Niche souhaitée
          <input value={niche} onChange={(event) => setNiche(event.target.value)} placeholder="ex. immobilier, éducation…" />
        </label>
        <label className="studio-form-wide">Public cible
          <input value={audience} onChange={(event) => setAudience(event.target.value)} placeholder="ex. débutants qui veulent comprendre le sujet" />
        </label>
        <label className="studio-form-wide">Preuve ou note de licence
          <textarea value={rightsNote} onChange={(event) => setRightsNote(event.target.value)} placeholder="URL de licence, propriétaire, autorisation, domaine public…" rows={3} />
        </label>
      </div>
      <button className="primary-button studio-submit" type="submit" disabled={loading || !url.trim()}>{loading ? "Préparation…" : "Créer le plan de production"}</button>
    </form>

    {error ? <div className="workspace-error" role="alert">{error}</div> : null}
    {plan ? <StudioPlanView plan={plan} /> : <div className="studio-empty"><strong>Le pipeline en six étapes</strong><span>Source autorisée → angle original → script → storyboard → contrôle des droits → export local.</span></div>}
  </section>;
}

function StudioProjectLibrary({ projects, loading, error, openingProject, onOpen }: { projects: StudioProjectSummary[]; loading: boolean; error: string | null; openingProject: string | null; onOpen: (projectId: string) => Promise<void> }) {
  return <section className="studio-library panel" aria-labelledby="studio-library-title">
    <div className="studio-library-heading">
      <div><p className="eyebrow">BIBLIOTHÈQUE PRIVÉE</p><h2 id="studio-library-title">Reprendre un projet</h2></div>
      <span>{loading ? "Chargement…" : `${projects.length} projet${projects.length > 1 ? "s" : ""}`}</span>
    </div>
    {error ? <p className="studio-library-error" role="alert">{error}</p> : null}
    {!loading && !projects.length && !error ? <p className="studio-library-empty">Les plans générés apparaîtront ici après leur première sauvegarde.</p> : null}
    {projects.length ? <div className="studio-project-list">{projects.map((project) => {
      const blocked = project.status === "blocked";
      return <article className="studio-project-card" key={project.projectId}>
        <div><span className={`studio-project-status ${blocked ? "blocked" : "review"}`}>{blocked ? "Droits à confirmer" : "Prêt pour relecture"}</span><h3>{project.sourceTitle}</h3><p>{project.niche} · mis à jour le {formatDate(project.updatedAt)}</p><small>{project.audience}</small></div>
        <button className="secondary-button" type="button" onClick={() => void onOpen(project.projectId)} disabled={openingProject !== null}>{openingProject === project.projectId ? "Ouverture…" : "Ouvrir"}</button>
      </article>;
    })}</div> : null}
  </section>;
}

function StudioPlanView({ plan }: { plan: StudioPlan }) {
  const blocked = plan.status === "blocked";
  function downloadPack(content: string, extension: "md" | "json") {
    const blob = new Blob([content], { type: extension === "md" ? "text/markdown;charset=utf-8" : "application/json;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `${plan.projectId}.${extension}`;
    anchor.click();
    URL.revokeObjectURL(url);
  }

  return <div className="studio-plan">
    <div className="studio-plan-top">
      <div className="studio-source-card">
        {plan.source.thumbnail ? <>
          {/* eslint-disable-next-line @next/next/no-img-element */}
          <img src={plan.source.thumbnail} alt="" />
        </> : <div className="studio-source-thumbnail-placeholder" aria-hidden="true">SOURCE</div>}
        <div><p className="eyebrow">SOURCE LUE · {plan.source.captionsAvailable ? "CAPTIONS DISPONIBLES" : "MÉTADONNÉES SEULEMENT"}</p><h2>{plan.source.title}</h2><p>{plan.source.channelName || "Chaîne inconnue"} · {plan.source.durationSeconds === null ? "durée inconnue" : formatDuration(plan.source.durationSeconds)} · {plan.source.publishedAt ? formatDate(plan.source.publishedAt) : "date inconnue"}</p></div>
      </div>
      <span className={`studio-status ${blocked ? "blocked" : "review"}`}>{blocked ? "Droits à confirmer" : "Prêt pour relecture"}</span>
    </div>

    {blocked ? <div className="studio-blocker"><strong>La production est bloquée tant que la source n’est pas autorisée.</strong>{plan.blockingReasons.map((reason) => <span key={reason}>{reason}</span>)}</div> : null}

    <div className="studio-delivery panel">
      <div><p className="eyebrow">SORTIE LOCALE</p><strong>{blocked ? "Pack de préparation" : "Pack de production"}</strong><p>{blocked ? "Exportez le brief pour rechercher une licence, sans utiliser la source comme asset." : "Exportez le brief et son manifeste pour poursuivre le travail dans vos outils locaux."}</p></div>
      <div className="studio-delivery-actions"><button className="primary-button" type="button" onClick={() => downloadPack(studioPlanToMarkdown(plan), "md")}>Télécharger .md</button><button className="secondary-button" type="button" onClick={() => downloadPack(studioPlanToManifest(plan), "json")}>Télécharger .json</button></div>
    </div>

    <section className="studio-strategy panel">
      <div className="studio-strategy-heading"><div><p className="eyebrow">MÉTHODE OPÉRATIONNELLE</p><h3>{plan.strategy.methodName}</h3><p>{plan.strategy.objective}</p></div><span className="studio-strategy-cadence">{plan.strategy.cadence}</span></div>
      <div className="studio-pill-row">{plan.strategy.pillars.map((pillar) => <span key={pillar}>{pillar}</span>)}</div>
      <div className="studio-automation-grid">{plan.strategy.steps.map((step) => <article key={step.id}><div className="studio-step-top"><strong>{step.label}</strong><OwnerBadge owner={step.owner} /></div><p>{step.action}</p><small><b>Sortie :</b> {step.output}</small><small><b>Garde :</b> {step.gate}</small></article>)}</div>
      <div className="studio-non-negotiables"><strong>Règles non négociables</strong>{plan.strategy.nonNegotiables.map((rule) => <span key={rule}>✓ {rule}</span>)}</div>
    </section>

    <div className="studio-grid">
      <section className="studio-panel studio-brief"><p className="eyebrow">BRIEF ORIGINAL</p><h3>{plan.brief.originalAngle}</h3><dl><div><dt>Niche</dt><dd>{plan.brief.niche}</dd></div><div><dt>Public</dt><dd>{plan.brief.audience}</dd></div><div><dt>Promesse</dt><dd>{plan.brief.promise}</dd></div><div><dt>Différenciation</dt><dd>{plan.brief.differentiator}</dd></div></dl></section>
      <section className="studio-panel"><div className="studio-panel-heading"><div><p className="eyebrow">SCRIPT DE TRAVAIL</p><h3>Expression originale à relire</h3></div><span>Projet {plan.projectId}</span></div><pre className="studio-script">{plan.script}</pre></section>
    </div>

    <div className="studio-grid studio-grid-bottom">
      <section className="studio-panel"><p className="eyebrow">STORYBOARD</p><h3>Découpage vertical 9:16</h3><div className="studio-scenes">{plan.storyboard.map((scene) => <article key={scene.timecode}><span>{scene.timecode}</span><strong>{scene.purpose}</strong><p>{scene.visual}</p><small>{scene.narration}</small></article>)}</div></section>
      <section className="studio-panel"><p className="eyebrow">CONTRÔLE AVANT EXPORT</p><h3>Checklist de sécurité</h3><div className="studio-checks">{plan.checks.map((check) => <div key={check.label}><span className="studio-check-icon">{check.required ? "!" : "✓"}</span><p><strong>{check.label}</strong><small>{check.detail}</small></p></div>)}</div><h3 className="studio-subheading">Assets à préparer</h3><ul className="studio-list">{plan.assetChecklist.map((item) => <li key={item}>{item}</li>)}</ul></section>
    </div>

    <div className="studio-next"><div><p className="eyebrow">PROCHAINES ACTIONS</p>{plan.nextActions.map((action) => <span key={action}>{action}</span>)}</div><p>{plan.sourcePolicy}</p></div>
  </div>;
}

function OwnerBadge({ owner }: { owner: StudioAutomationOwner }) {
  return <span className={`studio-owner studio-owner-${owner}`}>{owner}</span>;
}
