"use client";

import { useEffect, useMemo, useRef, useState, type SyntheticEvent } from "react";
import {
  canonicalizeTikTokUrl,
  comparisonToCapCutMarkdown,
  defaultComparisonSourceA,
  defaultComparisonSourceB,
  defaultVideoComparisonProject,
  sourceKey,
  type ComparisonLayout,
  type ComparisonPrice,
  type ComparisonSource,
  type ComparisonUsageStatus,
  type ComparisonRightsStatus,
  type VideoComparisonProject,
} from "../domain/video-comparison";
import { makeBlankProductionProject } from "../domain/content-production";
import type { StudioRoute } from "../features/studio/studio-session";
import {
  downloadTextFile,
  productionWorkspace,
  useProductionWorkspace,
} from "../features/production/workspace-store";

type SourceRole = "a" | "b";

const usageOptions: ComparisonUsageStatus[] = ["à étudier", "étudiée", "utilisée", "publiée"];
const rightsOptions: ComparisonRightsStatus[] = ["inconnu", "à demander", "autorisé", "original"];
const layoutOptions: Array<{ value: ComparisonLayout; label: string }> = [
  { value: "split", label: "A en haut · B en bas" },
  { value: "source-a-full", label: "A plein écran" },
  { value: "source-b-full", label: "B plein écran" },
];

function formatPrice(price: ComparisonPrice): string {
  if (price.min === null && price.max === null) return "À chiffrer";
  if (price.min === null) return `≤ ${price.max} ${price.currency}`;
  if (price.max === null) return `≥ ${price.min} ${price.currency}`;
  return `${price.min}–${price.max} ${price.currency}`;
}

function sourceLabel(source: ComparisonSource, role: SourceRole): string {
  return source.label || `Maison ${role.toUpperCase()}`;
}

function sameSource(left: ComparisonSource, right: ComparisonSource): boolean {
  const leftKey = sourceKey(left);
  const rightKey = sourceKey(right);
  return Boolean(leftKey && rightKey && leftKey === rightKey);
}

export default function VideoComparisonBuilder({ projectId = "", onNavigate }: { projectId?: string; onNavigate?: (next: Partial<StudioRoute>) => void } = {}) {
  const workspace = useProductionWorkspace();
  const project = workspace.projects.find((item) => item.projectId === projectId) || workspace.projects.find((item) => !item.archivedAt) || workspace.projects[0];
  const [draft, setDraft] = useState<VideoComparisonProject | null>(null);
  const [previewUrls, setPreviewUrls] = useState<{ a: string; b: string }>({ a: "", b: "" });
  const [previewSegmentId, setPreviewSegmentId] = useState("");
  const [registryQuery, setRegistryQuery] = useState("");
  const [notice, setNotice] = useState("");
  const [previewErrors, setPreviewErrors] = useState<{ a: boolean; b: boolean }>({ a: false, b: false });
  const previewVideoA = useRef<HTMLVideoElement>(null);
  const previewVideoB = useRef<HTMLVideoElement>(null);

  useEffect(() => {
    if (!project) return;
    setDraft(project.comparison || defaultVideoComparisonProject());
    setPreviewErrors({ a: false, b: false });
  }, [project?.projectId, project?.comparison]);

  useEffect(() => () => {
    if (previewUrls.a) URL.revokeObjectURL(previewUrls.a);
    if (previewUrls.b) URL.revokeObjectURL(previewUrls.b);
  }, [previewUrls.a, previewUrls.b]);

  const registryMatches = useMemo(() => {
    if (!project || !draft) return { a: [], b: [] };
    const otherProjects = workspace.projects.filter((item) => item.projectId !== project.projectId);
    const findMatches = (source: ComparisonSource) => otherProjects.flatMap((item) => {
      const sources = item.comparison ? [item.comparison.sourceA, item.comparison.sourceB] : [];
      return sources.some((candidate) => sameSource(candidate, source)) ? [item] : [];
    });
    return { a: findMatches(draft.sourceA), b: findMatches(draft.sourceB) };
  }, [draft, project, workspace.projects]);

  const registryEntries = useMemo(() => workspace.projects.flatMap((item) => item.comparison ? [
    { projectId: item.projectId, projectTitle: item.title, role: "A" as const, source: item.comparison.sourceA },
    { projectId: item.projectId, projectTitle: item.title, role: "B" as const, source: item.comparison.sourceB },
  ] : []), [workspace.projects]);
  const registryResults = useMemo(() => {
    const query = registryQuery.trim().toLocaleLowerCase();
    if (!query) return [];
    return registryEntries.filter((entry) => [entry.source.label, entry.source.canonicalUrl, entry.source.videoId, entry.source.creator, entry.source.fileName, entry.projectTitle].some((value) => value.toLocaleLowerCase().includes(query))).slice(0, 12);
  }, [registryEntries, registryQuery]);

  const selectedSegment = draft?.timeline.find((segment) => segment.id === previewSegmentId) || draft?.timeline[0];
  const selectedLayout = selectedSegment?.layout || "split";
  const canPrepare = Boolean(draft && draft.sourceA.canonicalUrl && draft.sourceB.canonicalUrl && draft.hook.trim() && draft.reveal.trim() && draft.cta.trim());
  const rightsWarning = draft && [draft.sourceA, draft.sourceB].some((source) => source.rightsStatus !== "autorisé" && source.rightsStatus !== "original");

  useEffect(() => {
    if (!selectedSegment) return;
    if (previewVideoA.current?.readyState && previewVideoA.current.readyState >= 1) previewVideoA.current.currentTime = selectedSegment.sourceAStartSeconds;
    if (previewVideoB.current?.readyState && previewVideoB.current.readyState >= 1) previewVideoB.current.currentTime = selectedSegment.sourceBStartSeconds;
  }, [selectedSegment?.id, selectedSegment?.sourceAStartSeconds, selectedSegment?.sourceBStartSeconds]);

  if (!workspace.hydrated || !draft) {
    return <section className="comparison-builder comparison-builder-loading" aria-busy="true"><p>Ouverture du comparateur…</p></section>;
  }
  if (!project) {
    return <section className="comparison-builder"><p>Crée d’abord un projet vidéo dans Production.</p></section>;
  }
  const currentDraft = draft as VideoComparisonProject;

  function updateDraft(patch: Partial<VideoComparisonProject>) {
    setDraft((current) => current ? { ...current, ...patch, updatedAt: new Date().toISOString() } : current);
    setNotice("");
  }

  function updateSource(role: SourceRole, patch: Partial<ComparisonSource>) {
    setDraft((current) => {
      if (!current) return current;
      const key = role === "a" ? "sourceA" : "sourceB";
      const otherKey = role === "a" ? "sourceB" : "sourceA";
      const nextSource = { ...current[key], ...patch };
      const nextOther = patch.placement ? { ...current[otherKey], placement: patch.placement === "top" ? "bottom" : "top" } : current[otherKey];
      return { ...current, [key]: nextSource, [otherKey]: nextOther, updatedAt: new Date().toISOString() };
    });
    setNotice("");
  }

  function updatePrice(role: SourceRole, patch: Partial<ComparisonPrice>) {
    setDraft((current) => {
      if (!current) return current;
      const key = role === "a" ? "priceA" : "priceB";
      return { ...current, [key]: { ...current[key], ...patch }, updatedAt: new Date().toISOString() };
    });
    setNotice("");
  }

  function updateUrl(role: SourceRole, value: string) {
    const normalized = canonicalizeTikTokUrl(value);
    updateSource(role, { canonicalUrl: normalized.url, videoId: normalized.videoId });
  }

  function handleFile(role: SourceRole, file: File | undefined) {
    if (!file) return;
    const url = URL.createObjectURL(file);
    setPreviewUrls((current) => {
      const old = current[role];
      if (old) URL.revokeObjectURL(old);
      return { ...current, [role]: url };
    });
    setPreviewErrors((current) => ({ ...current, [role]: false }));
    updateSource(role, { fileName: file.name, localPath: `Fichier choisi dans le navigateur · ${file.name}` });
    setNotice(`Aperçu local chargé pour ${role.toUpperCase()} : ${file.name}`);
  }

  function updateVideoMetadata(role: SourceRole, event: SyntheticEvent<HTMLVideoElement>) {
    const video = event.currentTarget;
    updateSource(role, {
      durationSeconds: Number.isFinite(video.duration) ? Number(video.duration.toFixed(2)) : null,
      width: video.videoWidth || null,
      height: video.videoHeight || null,
    });
  }

  function reuseSource(role: SourceRole, source: ComparisonSource) {
    updateSource(role, { ...source, sourceId: `comparison-source-${role}`, placement: role === "a" ? "top" : "bottom", usageStatus: source.usageStatus === "à étudier" ? "étudiée" : source.usageStatus });
    setRegistryQuery("");
    setNotice(`Source ${role.toUpperCase()} reprise depuis le registre. Vérifie les droits avant publication.`);
  }

  function save() {
    const saved: VideoComparisonProject = { ...currentDraft, updatedAt: new Date().toISOString() };
    productionWorkspace.setProjects((current) => current.map((item) => item.projectId === project.projectId ? { ...item, comparison: saved, updatedAt: saved.updatedAt } : item));
    setDraft(saved);
    setNotice("Comparatif enregistré dans le projet et disponible pour les recherches futures.");
  }

  async function copyPlan() {
    const plan = comparisonToCapCutMarkdown(currentDraft, project.title);
    try {
      await navigator.clipboard.writeText(plan);
      setNotice("Plan CapCut copié. Tu peux le coller dans tes notes de montage.");
    } catch {
      setNotice("Copie bloquée par le navigateur. Utilise Télécharger le plan.");
    }
  }

  function prepareForCapCut() {
    const prepared: VideoComparisonProject = { ...currentDraft, planStatus: "prêt pour CapCut", updatedAt: new Date().toISOString() };
    setDraft(prepared);
    productionWorkspace.setProjects((current) => current.map((item) => item.projectId === project.projectId ? { ...item, comparison: prepared, updatedAt: prepared.updatedAt } : item));
    setNotice("Prêt pour CapCut : la timeline et la checklist manuelle sont enregistrées.");
  }

  function updateSegment(id: string, patch: Partial<VideoComparisonProject["timeline"][number]>) {
    updateDraft({ timeline: currentDraft.timeline.map((segment) => segment.id === id ? { ...segment, ...patch } : segment) });
  }

  function addSegment() {
    const previous = currentDraft.timeline[currentDraft.timeline.length - 1];
    const start = previous?.endSeconds || 0;
    updateDraft({ timeline: [...currentDraft.timeline, { id: `comparison-segment-${Date.now()}`, startSeconds: start, endSeconds: start + 5, layout: "split", caption: "Nouveau plan", sourceAStartSeconds: 0, sourceBStartSeconds: 0, note: "" }] });
  }

  function createNewComparison() {
    const next = makeBlankProductionProject(`comparatif-constructions-${Date.now()}`, "Nouveau comparatif de constructions");
    const prepared = {
      ...next,
      niche: "Construction / micro-habitat",
      contentType: "Comparaison A/B",
      format: "Vidéo verticale 9:16",
      comparison: defaultVideoComparisonProject(),
    };
    productionWorkspace.setProjects((current) => [prepared, ...current]);
    onNavigate?.({ environment: "tools", tool: "comparison", projectId: prepared.projectId });
    setNotice("Nouveau comparatif créé. Remplace les deux sources puis complète les prix.");
  }

  function defaultLocalPreviewUrl(role: SourceRole, source: ComparisonSource): string {
    const reference = role === "a" ? defaultComparisonSourceA() : defaultComparisonSourceB();
    if (source.canonicalUrl !== reference.canonicalUrl || source.fileName !== reference.fileName) return "";
    return `/api/video/local-source?key=${role}`;
  }

  function previewDownloadUrl(value: string): string {
    return value.startsWith("/api/video/local-source") ? `${value}&download=1` : value;
  }

  function renderSource(role: SourceRole) {
    const source = role === "a" ? currentDraft.sourceA : currentDraft.sourceB;
    const matches = role === "a" ? registryMatches.a : registryMatches.b;
    const preview = previewUrls[role];
    const localPreview = defaultLocalPreviewUrl(role, source);
    const previewSource = preview || localPreview;
    const previewFailed = previewErrors[role];
    return (
      <article className="comparison-source-card">
        <div className="comparison-source-heading">
          <div><span className="comparison-eyebrow">SOURCE {role.toUpperCase()}</span><h3>{sourceLabel(source, role)}</h3></div>
          <span className={`comparison-placement comparison-placement-${source.placement}`}>{source.placement === "top" ? "Haut" : "Bas"}</span>
        </div>
        <label>Nom affiché<input value={source.label} onChange={(event) => updateSource(role, { label: event.target.value })} /></label>
        <label>URL TikTok<input value={source.canonicalUrl} onChange={(event) => updateUrl(role, event.target.value)} placeholder="https://www.tiktok.com/@.../video/..." />{source.canonicalUrl ? <a className="comparison-source-link" href={source.canonicalUrl} target="_blank" rel="noreferrer">Ouvrir la référence TikTok ↗</a> : null}</label>
        <p className="comparison-help">ID vidéo détecté : <code>{source.videoId || "à détecter"}</code></p>
        <div className="comparison-form-grid">
          <label>Créateur<input value={source.creator} onChange={(event) => updateSource(role, { creator: event.target.value })} /></label>
          <label>Statut d’utilisation<select value={source.usageStatus} onChange={(event) => updateSource(role, { usageStatus: event.target.value as ComparisonUsageStatus })}>{usageOptions.map((value) => <option key={value}>{value}</option>)}</select></label>
          <label>Droits documentés<select value={source.rightsStatus} onChange={(event) => updateSource(role, { rightsStatus: event.target.value as ComparisonRightsStatus })}>{rightsOptions.map((value) => <option key={value}>{value}</option>)}</select></label>
          <label>Placement par défaut<select value={source.placement} onChange={(event) => updateSource(role, { placement: event.target.value as "top" | "bottom" })}><option value="top">A en haut</option><option value="bottom">B en bas</option></select></label>
        </div>
        <label>Fichier local / chemin indiqué<textarea value={source.localPath} onChange={(event) => updateSource(role, { localPath: event.target.value })} rows={2} /></label>
        <label className="comparison-file-picker">Charger un aperçu local (optionnel)<input type="file" accept="video/*,.mp4" onChange={(event) => handleFile(role, event.target.files?.[0])} /></label>
        <div className="comparison-source-meta"><span>{source.fileName || "Nom de fichier à renseigner"}</span><span>{source.width && source.height ? `${source.width}×${source.height}` : "dimensions à contrôler"}</span><span>{source.durationSeconds ? `${source.durationSeconds} s` : "durée à contrôler"}</span></div>
        {previewSource && !previewFailed ? <div className="comparison-source-preview-wrap"><video className="comparison-source-preview" src={previewSource} controls muted playsInline onLoadedMetadata={(event) => updateVideoMetadata(role, event)} onError={() => setPreviewErrors((current) => ({ ...current, [role]: true }))} /><a className="comparison-source-download" href={previewDownloadUrl(previewSource)} download>Ouvrir / télécharger depuis l’interface ↗</a></div> : <div className="comparison-source-empty">{previewFailed ? "L’aperçu local n’a pas pu être ouvert. Choisis le MP4 ci-dessous pour le charger dans le navigateur." : "Choisis le MP4 pour voir l’aperçu ici."}</div>}
        <label>Notes de provenance<textarea value={source.notes} onChange={(event) => updateSource(role, { notes: event.target.value })} rows={2} /></label>
        <div className={`comparison-registry ${matches.length || source.usageStatus !== "à étudier" ? "has-match" : ""}`}>
          <strong>{matches.length ? `Déjà retrouvée dans ${matches.length} projet${matches.length > 1 ? "s" : ""}` : source.usageStatus === "à étudier" ? "Pas encore retrouvée dans un autre projet" : `Statut enregistré : ${source.usageStatus}`}</strong>
          {matches.length ? <span>{matches.map((item) => item.title).join(" · ")}</span> : <span>{source.usageStatus === "à étudier" ? "Enregistre ce comparatif pour que cette URL soit retrouvable à l’avenir." : "Mets à jour le statut après chaque étude, utilisation ou publication."}</span>}
        </div>
      </article>
    );
  }

  function renderPrice(role: SourceRole) {
    const price = role === "a" ? currentDraft.priceA : currentDraft.priceB;
    return (
      <article className="comparison-price-card">
        <div className="comparison-card-heading"><div><span className="comparison-eyebrow">MAISON {role.toUpperCase()}</span><h3>{formatPrice(price)}</h3></div><span className="comparison-confidence">Confiance {price.confidence}</span></div>
        <div className="comparison-form-grid comparison-price-fields">
          <label>Minimum<input type="number" min="0" value={price.min ?? ""} onChange={(event) => updatePrice(role, { min: event.target.value === "" ? null : Number(event.target.value) })} placeholder="ex. 25000" /></label>
          <label>Maximum<input type="number" min="0" value={price.max ?? ""} onChange={(event) => updatePrice(role, { max: event.target.value === "" ? null : Number(event.target.value) })} placeholder="ex. 45000" /></label>
          <label>Devise<input value={price.currency} onChange={(event) => updatePrice(role, { currency: event.target.value.toUpperCase() })} /></label>
          <label>Région<input value={price.region} onChange={(event) => updatePrice(role, { region: event.target.value })} /></label>
          <label>Niveau de confiance<select value={price.confidence} onChange={(event) => updatePrice(role, { confidence: event.target.value as ComparisonPrice["confidence"] })}><option>inconnue</option><option>faible</option><option>moyenne</option><option>élevée</option></select></label>
        </div>
        <label>Hypothèses obligatoires<textarea value={price.assumptions} onChange={(event) => updatePrice(role, { assumptions: event.target.value })} rows={3} /></label>
        <div className="comparison-form-grid"><label>Comprend<input value={price.includes} onChange={(event) => updatePrice(role, { includes: event.target.value })} /></label><label>Ne comprend pas<input value={price.excludes} onChange={(event) => updatePrice(role, { excludes: event.target.value })} /></label></div>
        <p className="comparison-help">Présente une fourchette et ses hypothèses, jamais un prix réel inventé à partir d’une vidéo.</p>
      </article>
    );
  }

  return (
    <section className="comparison-builder">
      <header className="comparison-builder-header">
        <div><p className="comparison-eyebrow">OUTIL DE PRODUCTION · CAPCUT MANUEL · 0 €</p><h1>Comparateur de deux constructions</h1><p>Prépare une vidéo A/B lisible, garde les URLs TikTok recherchables et récupère un plan précis pour le montage final dans CapCut.</p></div>
        <div className="comparison-header-actions"><button type="button" className="comparison-button comparison-button-primary" onClick={save}>Enregistrer dans le projet</button><button type="button" className="comparison-button" onClick={createNewComparison}>Nouveau comparatif</button><button type="button" className="comparison-button" onClick={() => void copyPlan()}>Copier le plan CapCut</button><button type="button" className="comparison-button" onClick={() => downloadTextFile(`${project.projectId}-comparatif-capcut.md`, comparisonToCapCutMarkdown(currentDraft, project.title), "text/markdown")}>Télécharger le plan</button><a className="comparison-button comparison-button-dark" href="https://www.capcut.com/" target="_blank" rel="noreferrer">Ouvrir CapCut ↗</a></div>
      </header>

      <div className="comparison-notice" role="status"><span>{currentDraft.planStatus}</span><p>Le montage, les recadrages et l’export restent manuels dans CapCut. Ici, on prépare, vérifie et trace.</p>{notice ? <strong>{notice}</strong> : null}</div>
      {rightsWarning ? <div className="comparison-warning" role="alert"><strong>Droits non confirmés.</strong> Les deux URL et les fichiers sont tracés, mais ne publie pas la vidéo tant que l’autorisation/licence n’est pas documentée.</div> : null}

      <section className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">01 · SOURCES + REGISTRE</span><h2>Les deux vidéos restent retrouvables</h2></div><p>Le lien TikTok est l’identifiant de recherche. Le fichier local sert au montage manuel et l’empreinte pourra être ajoutée plus tard.</p></div><div className="comparison-registry-search"><label>Rechercher une source déjà étudiée<input value={registryQuery} onChange={(event) => setRegistryQuery(event.target.value)} placeholder="URL, ID TikTok, créateur, fichier…" /></label>{registryQuery.trim() ? <div className="comparison-registry-results" role="listbox" aria-label="Résultats du registre">{registryResults.length ? registryResults.map((entry) => <div className="comparison-registry-result" key={`${entry.projectId}-${entry.role}`}><div><strong>{entry.source.label}</strong><span>{entry.source.videoId || entry.source.canonicalUrl} · {entry.projectTitle} · Source {entry.role}</span></div><div><button type="button" className="comparison-button" onClick={() => reuseSource("a", entry.source)}>Reprendre en A</button><button type="button" className="comparison-button" onClick={() => reuseSource("b", entry.source)}>Reprendre en B</button></div></div>) : <p>Aucun résultat dans les comparatifs enregistrés.</p>}</div> : <p className="comparison-help">La recherche porte sur les comparatifs enregistrés dans tes projets. Enregistre cette fiche pour qu’elle apparaisse ici plus tard.</p>}</div><div className="comparison-source-grid">{renderSource("a")}{renderSource("b")}</div></section>

      <section className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">02 · ESTIMATION PRUDENTE</span><h2>Quel prix pour chaque maison ?</h2></div><p>Complète les montants seulement avec une région, des hypothèses et un niveau de confiance visibles à l’écran.</p></div><div className="comparison-price-grid">{renderPrice("a")}{renderPrice("b")}</div></section>

      <section className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">03 · NARRATION</span><h2>Retenir l’attention avant la révélation</h2></div><p>Ne révèle pas quelle maison correspond à quel prix pendant les cinq premières secondes.</p></div><div className="comparison-copy-grid"><label><span>Accroche · 0 à 5 s</span><textarea value={currentDraft.hook} onChange={(event) => updateDraft({ hook: event.target.value })} rows={4} /></label><label><span>Révélation des prix</span><textarea value={currentDraft.reveal} onChange={(event) => updateDraft({ reveal: event.target.value })} rows={4} /></label><label><span>Appel à l’action final</span><textarea value={currentDraft.cta} onChange={(event) => updateDraft({ cta: event.target.value })} rows={4} /></label></div><div className="comparison-form-grid comparison-notes-grid"><label>Voix off<textarea value={currentDraft.voiceOverNote} onChange={(event) => updateDraft({ voiceOverNote: event.target.value })} rows={3} /></label><label>Musique / droits<textarea value={currentDraft.musicNote} onChange={(event) => updateDraft({ musicNote: event.target.value })} rows={3} /></label></div></section>

      <section className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">04 · PRÉVISUALISATION</span><h2>Une composition compréhensible avant CapCut</h2></div><div className="comparison-preview-controls"><label>Plan à regarder<select value={selectedSegment?.id || ""} onChange={(event) => setPreviewSegmentId(event.target.value)}>{currentDraft.timeline.map((segment) => <option key={segment.id} value={segment.id}>{segment.startSeconds}–{segment.endSeconds} s · {segment.caption}</option>)}</select></label></div></div><div className={`comparison-preview comparison-preview-${selectedLayout}`}><div className="comparison-preview-video comparison-preview-a">{previewUrls.a || defaultLocalPreviewUrl("a", currentDraft.sourceA) ? <video ref={previewVideoA} src={previewUrls.a || defaultLocalPreviewUrl("a", currentDraft.sourceA)} controls muted playsInline onLoadedMetadata={(event) => { if (selectedSegment) event.currentTarget.currentTime = selectedSegment.sourceAStartSeconds; }} /> : <span>Maison A<br /><small>charge le MP4 ci-dessus</small></span>}</div><div className="comparison-preview-video comparison-preview-b">{previewUrls.b || defaultLocalPreviewUrl("b", currentDraft.sourceB) ? <video ref={previewVideoB} src={previewUrls.b || defaultLocalPreviewUrl("b", currentDraft.sourceB)} controls muted playsInline onLoadedMetadata={(event) => { if (selectedSegment) event.currentTarget.currentTime = selectedSegment.sourceBStartSeconds; }} /> : <span>Maison B<br /><small>charge le MP4 ci-dessus</small></span>}</div><div className="comparison-preview-label">{selectedSegment?.caption || "A en haut · B en bas"}</div></div><p className="comparison-help">Le plan sélectionné positionne automatiquement les deux lecteurs au bon instant. Dans CapCut, chaque demi-écran fait environ 1080×960. Conserve les vidéos verticales au centre avec un fond flou latéral, puis passe ponctuellement en plein écran selon la timeline.</p></section>

      <section className="comparison-section"><div className="comparison-section-heading"><div><span className="comparison-eyebrow">05 · PLAN CAPCUT</span><h2>Timeline à reproduire manuellement</h2></div><button type="button" className="comparison-button comparison-button-primary" onClick={addSegment}>+ Ajouter un plan</button></div><div className="comparison-timeline-table"><div className="comparison-timeline-head"><span>Temps</span><span>Disposition</span><span>Texte / intention</span><span>Départ A / B</span><span>Action</span></div>{currentDraft.timeline.map((segment) => <div className="comparison-timeline-row" key={segment.id}><div className="comparison-time-fields"><input type="number" min="0" step="0.1" value={segment.startSeconds} onChange={(event) => updateSegment(segment.id, { startSeconds: Number(event.target.value) })} aria-label="Début en secondes" /><span>→</span><input type="number" min="0" step="0.1" value={segment.endSeconds} onChange={(event) => updateSegment(segment.id, { endSeconds: Number(event.target.value) })} aria-label="Fin en secondes" /></div><select value={segment.layout} onChange={(event) => updateSegment(segment.id, { layout: event.target.value as ComparisonLayout })}>{layoutOptions.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}</select><label className="comparison-inline-field"><span className="sr-only">Texte du plan</span><input value={segment.caption} onChange={(event) => updateSegment(segment.id, { caption: event.target.value })} /></label><div className="comparison-time-fields"><input type="number" min="0" step="0.1" value={segment.sourceAStartSeconds} onChange={(event) => updateSegment(segment.id, { sourceAStartSeconds: Number(event.target.value) })} aria-label="Départ source A" /><span>/</span><input type="number" min="0" step="0.1" value={segment.sourceBStartSeconds} onChange={(event) => updateSegment(segment.id, { sourceBStartSeconds: Number(event.target.value) })} aria-label="Départ source B" /></div><button type="button" className="comparison-icon-button" onClick={() => updateDraft({ timeline: currentDraft.timeline.filter((item) => item.id !== segment.id) })} aria-label={`Supprimer ${segment.caption}`}>×</button><textarea className="comparison-timeline-note" value={segment.note} onChange={(event) => updateSegment(segment.id, { note: event.target.value })} rows={2} placeholder="Note CapCut" /></div>)}</div><div className="comparison-capcut-checklist"><strong>Checklist dans CapCut</strong><span>☐ Projet 1080×1920 · 30 fps</span><span>☐ A en haut, B en bas sur les plans split</span><span>☐ Audio original des deux vidéos coupé</span><span>☐ Voix off + musique autorisée</span><span>☐ Sous-titres relus et export contrôlé</span></div><button type="button" className="comparison-button comparison-button-dark comparison-prepare-button" disabled={!canPrepare} onClick={prepareForCapCut}>Marquer « prêt pour CapCut »</button></section>
    </section>
  );
}
