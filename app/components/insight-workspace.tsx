"use client";

import { useMemo, useState } from "react";
import type { ContentIdea, ContentRole, IdeaStatus } from "../domain/ideas";
import type { ChannelComparison, KeywordResearch, VideoAnalysisReport } from "../domain/insights";
import type { Platform } from "../domain/platform";
import type { TrackedChannel } from "../lib/tracked-channels";
import {
  useAnalyzeVideoMutation,
  useCompareChannelsMutation,
  useContentIdeasQuery,
  useGenerateContentIdeasMutation,
  useSearchKeywordsMutation,
  useUpdateContentIdeaStatusMutation,
} from "../store/api";
import { contentLibraryChannels, contentLibrarySeedCount, type LibraryChannel } from "../features/ideas/content-library";
import { formatCompact, formatDate } from "../features/tracking/formatters";
import CreatorStudio from "./creator-studio";
import CapCutSpeechStudio from "./capcut-speech-studio";
import VideoComposer from "./video-composer";
import VideoCapture from "./video-capture";

export type WorkspaceView = "watchlist" | "compare" | "research" | "ideas" | "video" | "capture" | "speech" | "editor" | "studio";

export default function InsightWorkspace({ view, trackedChannels, studioSeed, onUseIdea }: { view: Exclude<WorkspaceView, "watchlist">; trackedChannels: TrackedChannel[]; studioSeed?: ContentIdea | null; onUseIdea?: (idea: ContentIdea) => void }) {
  if (view === "compare") return <ComparisonLab trackedChannels={trackedChannels} />;
  if (view === "research") return <ResearchLab trackedChannels={trackedChannels} />;
  if (view === "ideas") return <IdeasLab trackedChannels={trackedChannels} onUseIdea={onUseIdea} />;
  if (view === "studio") return <CreatorStudio seed={studioSeed} />;
  if (view === "capture") return <VideoCapture />;
  if (view === "speech") return <CapCutSpeechStudio />;
  if (view === "editor") return <VideoComposer />;
  return <VideoLab />;
}

function WorkspaceFrame({ eyebrow, title, intro, children }: { eyebrow: string; title: string; intro: string; children: React.ReactNode }) {
  return <section className="workspace-frame">
    <div className="workspace-heading"><div><p className="eyebrow">{eyebrow}</p><h1>{title}</h1><p>{intro}</p></div><span className="workspace-zero">0 € · données publiques</span></div>
    {children}
  </section>;
}

function PlatformPicker({ value, onChange }: { value: Platform; onChange: (platform: Platform) => void }) {
  return <div className="platform-picker" aria-label="Plateforme à analyser">
    <button type="button" className={value === "youtube" ? "selected" : ""} onClick={() => onChange("youtube")} aria-pressed={value === "youtube"}>YouTube</button>
    <button type="button" className={value === "tiktok" ? "selected" : ""} onClick={() => onChange("tiktok")} aria-pressed={value === "tiktok"}>TikTok</button>
  </div>;
}

function ComparisonLab({ trackedChannels }: { trackedChannels: TrackedChannel[] }) {
  const [platform, setPlatform] = useState<Platform>("youtube");
  const [selected, setSelected] = useState<string[]>([]);
  const [compareChannels, comparisonState] = useCompareChannelsMutation();
  const comparison = comparisonState.data;
  const loading = comparisonState.isLoading;
  const error = readRequestError(comparisonState.error);
  const available = trackedChannels.filter((channel) => channel.platform === platform);

  function changePlatform(next: Platform) { setPlatform(next); setSelected([]); comparisonState.reset(); }
  function toggle(channelId: string) { setSelected((current) => current.includes(channelId) ? current.filter((id) => id !== channelId) : current.length >= 10 ? current : [...current, channelId]); }
  async function runComparison() {
    try { await compareChannels({ channelIds: selected, platform }).unwrap(); } catch { /* RTK Query exposes the error in comparisonState. */ }
  }

  return <WorkspaceFrame eyebrow="LECTURE COMPARATIVE · 03" title="Comparer les concurrents, sans perdre le contexte." intro="Confrontez les signaux publics de plusieurs profils d’une même plateforme, puis lisez les écarts de cadence, de formats et de sujets.">
    <div className="workspace-toolbar"><PlatformPicker value={platform} onChange={changePlatform} /><span>{selected.length}/10 sélectionnés</span><button className="primary-button" type="button" onClick={() => void runComparison()} disabled={loading || selected.length < 2}>{loading ? "Collecte…" : "Comparer"}</button></div>
    <div className="selection-grid">{available.map((channel) => <button key={`${channel.platform}-${channel.channelId}`} type="button" className={`selection-card ${selected.includes(channel.channelId) ? "selected" : ""}`} onClick={() => toggle(channel.channelId)} aria-pressed={selected.includes(channel.channelId)}><strong>{channel.channelName}</strong><span>{channel.groupName || "Sans groupe"}</span><small>{channel.channelUrl}</small></button>)}</div>
    {!available.length ? <EmptyState text={`Ajoutez d’abord des profils ${platform === "youtube" ? "YouTube" : "TikTok"} dans la Watchlist.`} /> : null}
    {error ? <div className="workspace-error" role="alert">{error}</div> : null}
    {comparison ? <ComparisonResult comparison={comparison} /> : <div className="workspace-hint">Les métriques privées comme la rétention, le CTR et les impressions des concurrents restent indisponibles. Les champs non publics sont affichés en N/D.</div>}
  </WorkspaceFrame>;
}

function ComparisonResult({ comparison }: { comparison: ChannelComparison }) {
  const successful = comparison.results.filter((row) => !row.error);
  return <div className="comparison-result"><div className="result-meta">{successful.length}/{comparison.results.length} disponibles · capture du {formatDate(comparison.capturedAt)}</div><div className="comparison-table-wrap"><table className="comparison-table"><thead><tr><th>Profil</th><th>Abonnés</th><th>Vues médianes</th><th>Vues moyennes</th><th>Cadence</th><th>Formats</th><th>Vues / abonnés</th><th>Thèmes</th></tr></thead><tbody>{comparison.results.map((row) => <tr key={`${row.platform || "youtube"}-${row.channelId}`}><td><strong>{row.channelName}</strong><small>{row.handle}</small>{row.error ? <small className="error-text">{row.error}</small> : null}</td><td>{formatCompact(row.subscriberCount)}</td><td>{formatCompact(row.medianViews)}</td><td>{formatCompact(row.averageViews ?? null)}</td><td>{row.postsLast30Days} / 30 j</td><td>{row.shortShare === null ? "N/D" : `${row.shortShare} % court`}</td><td>{row.medianViewsPerSubscriber === null ? "N/D" : `${row.medianViewsPerSubscriber} %`}</td><td>{row.themes.slice(0, 2).join(" · ") || "À préciser"}</td></tr>)}</tbody></table></div><p className="workspace-source">{comparison.sourceNote}</p></div>;
}

function ResearchLab({ trackedChannels }: { trackedChannels: TrackedChannel[] }) {
  const [platform, setPlatform] = useState<Platform>("youtube");
  const [query, setQuery] = useState("");
  const [mode, setMode] = useState<"keywords" | "trends">("keywords");
  const [selected, setSelected] = useState<string[]>([]);
  const [searchKeywords, researchState] = useSearchKeywordsMutation();
  const research = researchState.data;
  const loading = researchState.isLoading;
  const error = readRequestError(researchState.error);
  const available = trackedChannels.filter((channel) => channel.platform === platform);

  function changePlatform(next: Platform) { setPlatform(next); setSelected([]); researchState.reset(); }
  async function runResearch() {
    try { await searchKeywords({ query, channelIds: selected, kind: mode, platform }).unwrap(); } catch { /* RTK Query exposes the error in researchState. */ }
  }

  return <WorkspaceFrame eyebrow="RECHERCHE ÉDITORIALE · 04" title="Trouver les sujets avant de tourner." intro="Croisez les publications publiques, les hashtags et les suggestions pour faire émerger des mots-clés et des tendances testables.">
    <div className="research-form"><PlatformPicker value={platform} onChange={changePlatform} /><input value={query} onChange={(event) => setQuery(event.target.value)} placeholder={platform === "youtube" ? "ex. automatiser une chaîne YouTube" : "ex. astuces montage vidéo"} aria-label="Sujet à rechercher" /><select value={mode} onChange={(event) => setMode(event.target.value as "keywords" | "trends")} aria-label="Type de recherche"><option value="keywords">Mots-clés</option><option value="trends">Tendances relatives</option></select><button className="primary-button" type="button" onClick={() => void runResearch()} disabled={loading || !query.trim()}>{loading ? "Recherche…" : "Rechercher"}</button></div>
    <div className="chip-row">{available.map((channel) => <button key={`${channel.platform}-${channel.channelId}`} type="button" className={`filter-chip ${selected.includes(channel.channelId) ? "selected" : ""}`} onClick={() => setSelected((current) => current.includes(channel.channelId) ? current.filter((id) => id !== channel.channelId) : [...current, channel.channelId])}>{channel.channelName}</button>)}</div>
    {error ? <div className="workspace-error" role="alert">{error}</div> : null}
    {research ? <ResearchResult research={research} /> : <div className="workspace-hint">Les résultats sont relatifs : fréquence dans l’échantillon, présence récente, profils concernés, hashtags et suggestions. Aucun volume exact n’est affiché.</div>}
  </WorkspaceFrame>;
}

function ResearchResult({ research }: { research: KeywordResearch }) {
  return <div className="research-result"><div className="result-meta">{research.results.length} signaux · {formatDate(research.capturedAt)} · <a href={research.googleTrendsUrl} target="_blank" rel="noreferrer">ouvrir Google Trends ↗</a></div><div className="keyword-grid">{research.results.map((result) => <article className="keyword-card" key={`${result.term}-${result.source}`}><strong>{result.term}</strong><span>{result.trend} · {result.confidence || "relative"}</span><small>{result.frequency ? `${result.frequency} occurrence(s) · ${result.channelCount} profil(s)` : result.source}{result.phraseType ? ` · ${result.phraseType}` : ""}</small></article>)}</div><p className="workspace-source">{research.sourceNote}</p></div>;
}

function IdeasLab({ trackedChannels, onUseIdea }: { trackedChannels: TrackedChannel[]; onUseIdea?: (idea: ContentIdea) => void }) {
  const [platform, setPlatform] = useState<Platform>("youtube");
  const [query, setQuery] = useState("");
  const [audience, setAudience] = useState("");
  const [selected, setSelected] = useState<string[]>([]);
  const [search, setSearch] = useState("");
  const [lineFilter, setLineFilter] = useState("");
  const [roleFilter, setRoleFilter] = useState<ContentRole | "all">("all");
  const [statusFilter, setStatusFilter] = useState<IdeaStatus | "all">("all");
  const { data: ideas = [], isLoading: ideasLoading, error: ideasQueryError } = useContentIdeasQuery(platform);
  const [generateIdeas, generationState] = useGenerateContentIdeasMutation();
  const [updateIdeaStatus, updateStatusState] = useUpdateContentIdeaStatusMutation();
  const [localError, setLocalError] = useState<string | null>(null);
  const loading = ideasLoading || generationState.isLoading || updateStatusState.isLoading;
  const error = localError || readRequestError(ideasQueryError) || readRequestError(generationState.error) || readRequestError(updateStatusState.error);
  const available = trackedChannels.filter((channel) => channel.platform === platform);
  const selectedLine = contentLibraryChannels.find((line) => line.key === lineFilter);
  const visibleIdeas = useMemo(() => {
    const normalizedSearch = search.trim().toLocaleLowerCase();
    return ideas.filter((idea) => {
      const searchable = `${idea.title} ${idea.angle} ${idea.keywords.join(" ")}`.toLocaleLowerCase();
      return (!normalizedSearch || searchable.includes(normalizedSearch))
        && Boolean(lineFilter && idea.channelKey === lineFilter)
        && (roleFilter === "all" || idea.contentRole === roleFilter)
        && (statusFilter === "all" || idea.status === statusFilter);
    });
  }, [ideas, lineFilter, roleFilter, search, statusFilter]);

  function changePlatform(next: Platform) { setLocalError(null); setPlatform(next); setSelected([]); setLineFilter(""); }
  async function runIdeas() {
    setLocalError(null);
    try { await generateIdeas({ query, channelIds: selected, platform, audience, channelKey: lineFilter || undefined }).unwrap(); }
    catch (reason) { setLocalError(reason instanceof Error ? reason.message : "La génération d’idées a échoué."); }
  }
  async function changeStatus(idea: ContentIdea, status: IdeaStatus) {
    if (idea.id === null) return;
    setLocalError(null);
    try { await updateIdeaStatus({ ideaId: idea.id, status }).unwrap(); }
    catch (reason) { setLocalError(reason instanceof Error ? reason.message : "Le statut n’a pas pu être modifié."); }
  }
  return <WorkspaceFrame eyebrow="ANALYSE D’UNE CHAÎNE · 06" title="Définir ce qui peut cohabiter sur une chaîne." intro="Choisissez une seule piste éditoriale, puis vérifiez la promesse, le public, les contenus compatibles et les sujets qui brouilleraient la chaîne.">
    <div className="library-summary"><strong>{selectedLine ? visibleIdeas.length : "—"}</strong><span>{selectedLine ? "idées compatibles visibles" : "choisissez une piste éditoriale"}</span><small>{ideas.length} idées enregistrées · {contentLibrarySeedCount} idées réparties par piste</small></div>
    <div className="library-filters"><PlatformPicker value={platform} onChange={changePlatform} /><select value={lineFilter} onChange={(event) => setLineFilter(event.target.value)} aria-label="Choisir la piste éditoriale"><option value="">Choisir la piste de cette chaîne…</option>{contentLibraryChannels.map((line) => <option value={line.key} key={line.key}>{line.label}</option>)}</select><input value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Rechercher dans cette piste…" aria-label="Rechercher dans la piste éditoriale" /><select value={roleFilter} onChange={(event) => setRoleFilter(event.target.value as ContentRole | "all")} aria-label="Filtrer par rôle"><option value="all">Tous les rôles</option><option value="cœur">Cœur</option><option value="adjacent">Adjacent</option><option value="expérimentation">Expérimentation</option></select><select value={statusFilter} onChange={(event) => setStatusFilter(event.target.value as IdeaStatus | "all")} aria-label="Filtrer par statut"><option value="all">Tous les statuts</option><option value="new">Nouvelles</option><option value="to_test">À tester</option><option value="produced">Produites</option><option value="published">Publiées</option><option value="discarded">Abandonnées</option></select></div>
    {selectedLine ? <EditorialLineGuide line={selectedLine} /> : <div className="library-selection-hint"><strong>Une chaîne à la fois</strong><p>Les idées des autres pistes restent séparées. Sélectionnez la promesse qui correspond à la chaîne que vous êtes en train de concevoir pour ne pas mélanger les publics.</p></div>}
    <div className="research-form"><input value={query} onChange={(event) => setQuery(event.target.value)} placeholder={selectedLine ? "Sujet à ajouter dans cette piste" : "Choisissez d’abord une piste éditoriale"} aria-label="Sujet des nouvelles idées" /><input value={audience} onChange={(event) => setAudience(event.target.value)} placeholder="Public cible, facultatif" aria-label="Public cible" /><button className="primary-button" type="button" onClick={() => void runIdeas()} disabled={loading || !available.length || !selectedLine}>{!selectedLine ? "Choisir une piste" : loading ? "Création…" : "Générer 5 idées"}</button></div>
    <div className="chip-row">{available.map((channel) => <button key={`${channel.platform}-${channel.channelId}`} type="button" className={`filter-chip ${selected.includes(channel.channelId) ? "selected" : ""}`} onClick={() => setSelected((current) => current.includes(channel.channelId) ? current.filter((id) => id !== channel.channelId) : [...current, channel.channelId])}>{channel.channelName}</button>)}</div>
    {error ? <div className="workspace-error" role="alert">{error}</div> : null}
    {loading && !ideas.length ? <div className="workspace-hint">Chargement de la bibliothèque…</div> : selectedLine && !visibleIdeas.length ? <div className="workspace-hint">Aucune idée ne correspond à ces filtres dans cette piste. Réinitialisez la recherche ou générez de nouvelles idées.</div> : selectedLine ? <div className="idea-grid">{visibleIdeas.map((idea) => <article className="idea-card" key={idea.id || idea.libraryKey || idea.title}><div className="idea-card-top"><span>{idea.format}</span><strong>{selectedLine.shortLabel}</strong></div><div className="idea-card-context"><span>{idea.contentRole || "générée"}</span><span>{idea.libraryKey ? "bibliothèque" : "watchlist"}</span></div><h2>{idea.title}</h2><p>{idea.angle}</p><dl><div><dt>Accroche</dt><dd>{idea.hook}</dd></div><div><dt>Promesse</dt><dd>{idea.promise}</dd></div><div><dt>Public</dt><dd>{idea.audience}</dd></div></dl><div className="idea-structure">{idea.structure.map((step) => <span key={step}>{step}</span>)}</div><p className="idea-reason">{idea.reason}</p><div className="idea-footer"><span>Risque d’originalité : {idea.originalityRisk}</span><select value={idea.status} onChange={(event) => void changeStatus(idea, event.target.value as IdeaStatus)} aria-label={`Statut de ${idea.title}`}><option value="new">Nouvelle</option><option value="to_test">À tester</option><option value="produced">Produite</option><option value="published">Publiée</option><option value="discarded">Abandonnée</option></select></div>{onUseIdea ? <button className="secondary-button idea-studio-button" type="button" onClick={() => onUseIdea(idea)}>Préparer dans le Studio</button> : null}</article>)}</div> : null}
  </WorkspaceFrame>;
}

function EditorialLineGuide({ line }: { line: LibraryChannel }) {
  return <section className="editorial-line-guide" aria-labelledby="editorial-line-title"><div className="editorial-line-heading"><div><p className="eyebrow">PISTE DE LA CHAÎNE</p><h2 id="editorial-line-title">{line.label}</h2><p>{line.promise}</p></div><span>{line.audience}</span></div><div className="editorial-line-rules"><div className="line-rule-core"><strong>Cœur</strong><p>{line.coreContent}</p></div><div className="line-rule-compatible"><strong>Compatible</strong><p>{line.compatibleContent}</p></div><div className="line-rule-avoid"><strong>À éviter</strong><p>{line.avoidContent}</p></div></div><p className="editorial-line-test"><strong>Test de cohérence :</strong> le même spectateur doit comprendre pourquoi cette vidéo appartient à cette chaîne, même si le format change.</p></section>;
}

function VideoLab() {
  const [url, setUrl] = useState("");
  const [analyzeVideo, analysisState] = useAnalyzeVideoMutation();
  const report = analysisState.data;
  const loading = analysisState.isLoading;
  const [error, setError] = useState<string | null>(null);
  async function runAnalysis() { setError(null); try { await analyzeVideo({ url }).unwrap(); } catch (reason) { setError(reason instanceof Error ? reason.message : "L’analyse vidéo a échoué."); } }
  return <WorkspaceFrame eyebrow="LABORATOIRE VIDÉO · 05" title="Comprendre une vidéo, sans la copier." intro="Décortiquez la promesse, la structure et les mécanismes éditoriaux d’une vidéo publique pour créer votre propre version.">
    <div className="research-form"><input value={url} onChange={(event) => setUrl(event.target.value)} placeholder="URL YouTube ou TikTok publique" aria-label="URL de la vidéo" /><button className="primary-button" type="button" onClick={() => void runAnalysis()} disabled={loading || !url.trim()}>{loading ? "Analyse…" : "Analyser la vidéo"}</button></div>
    {error ? <div className="workspace-error" role="alert">{error}</div> : null}
    {report ? <VideoReport report={report} /> : <div className="workspace-hint">Les métadonnées et sous-titres publics sont utilisés lorsqu’ils existent. La vidéo source n’est pas téléchargée automatiquement.</div>}
  </WorkspaceFrame>;
}

function VideoReport({ report }: { report: VideoAnalysisReport }) {
  return <div className="video-report"><div className="video-report-top">{report.thumbnail ? <><span className="sr-only">Miniature de la vidéo analysée</span>
        {/* External report thumbnails are intentionally rendered as plain images. */}
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img src={report.thumbnail} alt="" /></> : null}<div><p className="eyebrow">PLAN D’ADAPTATION · {(report.platform || "youtube").toUpperCase()}</p><h2>{report.title}</h2><span>{report.channelName || "Profil inconnu"} · {report.transcriptStatus} · {formatCompact(report.views)} vues</span></div></div><div className="report-grid"><div><h3>Lecture éditoriale</h3><div className="report-row"><strong>Public probable</strong><p>{report.audience || "Non détecté"}</p></div><div className="report-row"><strong>Promesse</strong><p>{report.promise || "Non détectée"}</p></div><div className="report-row"><strong>Format et rythme</strong><p>{report.format || "Non détecté"} · {report.pace || "non mesuré"}</p></div><h3>Structure détectée</h3>{report.structure.map((item) => <div className="report-row" key={`${item.label}-${item.detail}`}><strong>{item.label}</strong><p>{item.detail}</p></div>)}</div><div><h3>Principes adaptables</h3>{(report.adaptationPlan || report.inspiration).map((item) => <p className="report-note" key={item}>{item}</p>)}<h3>Motifs observés</h3>{report.patterns.map((item) => <p className="report-note" key={item}>{item}</p>)}</div></div>{report.transcriptExcerpt ? <details className="transcript-preview"><summary>Voir un extrait de transcription</summary><p>{report.transcriptExcerpt}</p></details> : null}<p className="workspace-source">{report.caution}</p></div>;
}

function EmptyState({ text }: { text: string }) { return <div className="workspace-empty">{text}</div>; }

function readRequestError(error: unknown): string | null {
  if (!error) return null;
  if (typeof error === "object" && error && "data" in error) {
    const data = (error as { data?: { error?: string } }).data;
    if (data?.error) return data.error;
  }
  if (typeof error === "object" && error && "error" in error) {
    const message = (error as { error?: string }).error;
    if (message) return message;
  }
  return "La requête est indisponible.";
}
