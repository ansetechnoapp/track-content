"use client";

import { useState } from "react";
import type { TrackedChannel } from "../lib/tracked-channels";
import type { ChannelComparison, KeywordResearch, VideoAnalysisReport } from "../domain/insights";
import { analyzeVideo, compareChannels, searchKeywords } from "../features/insights/api-client";
import { formatCompact, formatDate } from "../features/tracking/formatters";

export type WorkspaceView = "watchlist" | "compare" | "research" | "video";

export default function InsightWorkspace({ view, trackedChannels }: { view: Exclude<WorkspaceView, "watchlist">; trackedChannels: TrackedChannel[] }) {
  if (view === "compare") return <ComparisonLab trackedChannels={trackedChannels} />;
  if (view === "research") return <ResearchLab trackedChannels={trackedChannels} />;
  return <VideoLab />;
}

function WorkspaceFrame({ eyebrow, title, intro, children }: { eyebrow: string; title: string; intro: string; children: React.ReactNode }) {
  return <section className="workspace-frame">
    <div className="workspace-heading"><div><p className="eyebrow">{eyebrow}</p><h1>{title}</h1><p>{intro}</p></div><span className="workspace-zero">0 € · données publiques</span></div>
    {children}
  </section>;
}

function ComparisonLab({ trackedChannels }: { trackedChannels: TrackedChannel[] }) {
  const [selected, setSelected] = useState<string[]>([]);
  const [comparison, setComparison] = useState<ChannelComparison | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  function toggle(channelId: string) {
    setSelected((current) => current.includes(channelId) ? current.filter((id) => id !== channelId) : current.length >= 10 ? current : [...current, channelId]);
  }

  async function runComparison() {
    setLoading(true); setError(null);
    try { setComparison(await compareChannels(selected)); } catch (reason) { setError(reason instanceof Error ? reason.message : "La comparaison a échoué."); } finally { setLoading(false); }
  }

  return <WorkspaceFrame eyebrow="LECTURE COMPARATIVE · 03" title="Comparer plusieurs chaînes, sans perdre le contexte." intro="Sélectionnez vos références, puis confrontez cadence, vues publiques, formats, thèmes et signaux éditoriaux.">
    <div className="workspace-toolbar"><span>{selected.length}/10 sélectionnées</span><button className="primary-button" type="button" onClick={() => void runComparison()} disabled={loading || selected.length < 2}>{loading ? "Collecte…" : "Comparer les chaînes"}</button></div>
    <div className="selection-grid">{trackedChannels.map((channel) => <button key={channel.channelId} type="button" className={`selection-card ${selected.includes(channel.channelId) ? "selected" : ""}`} onClick={() => toggle(channel.channelId)} aria-pressed={selected.includes(channel.channelId)}><strong>{channel.channelName}</strong><span>{channel.groupName || "Sans groupe"}</span><small>{channel.channelUrl}</small></button>)}</div>
    {!trackedChannels.length ? <EmptyState text="Ajoutez d’abord des chaînes dans la Watchlist." /> : null}
    {error ? <div className="workspace-error" role="alert">{error}</div> : null}
    {comparison ? <ComparisonResult comparison={comparison} /> : <div className="workspace-hint">La comparaison utilise les publications publiques récentes. Les données privées comme la rétention ou le CTR des concurrents restent indisponibles.</div>}
  </WorkspaceFrame>;
}

function ComparisonResult({ comparison }: { comparison: ChannelComparison }) {
  const successful = comparison.results.filter((row) => !row.error);
  return <div className="comparison-result"><div className="result-meta">{successful.length}/{comparison.results.length} disponibles · capture du {formatDate(comparison.capturedAt)}</div><div className="comparison-table-wrap"><table className="comparison-table"><thead><tr><th>Chaîne</th><th>Abonnés</th><th>Vues médianes</th><th>Cadence</th><th>Shorts</th><th>Vues / abonnés</th><th>Thèmes</th></tr></thead><tbody>{comparison.results.map((row) => <tr key={row.channelId}><td><strong>{row.channelName}</strong><small>{row.handle}</small>{row.error ? <small className="error-text">{row.error}</small> : null}</td><td>{formatCompact(row.subscriberCount)}</td><td>{formatCompact(row.medianViews)}</td><td>{row.postsLast30Days} / 30 j</td><td>{row.shortShare === null ? "N/D" : `${row.shortShare} %`}</td><td>{row.medianViewsPerSubscriber === null ? "N/D" : `${row.medianViewsPerSubscriber} %`}</td><td>{row.themes.slice(0, 2).join(" · ") || "À préciser"}</td></tr>)}</tbody></table></div><p className="workspace-source">{comparison.sourceNote}</p></div>;
}

function ResearchLab({ trackedChannels }: { trackedChannels: TrackedChannel[] }) {
  const [query, setQuery] = useState("");
  const [mode, setMode] = useState<"keywords" | "trends">("keywords");
  const [selected, setSelected] = useState<string[]>([]);
  const [research, setResearch] = useState<KeywordResearch | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function runResearch() {
    setLoading(true); setError(null);
    try { setResearch(await searchKeywords(query, selected, mode)); } catch (reason) { setError(reason instanceof Error ? reason.message : "La recherche a échoué."); } finally { setLoading(false); }
  }

  return <WorkspaceFrame eyebrow="RECHERCHE ÉDITORIALE · 04" title="Trouver les sujets avant de tourner." intro="Croisez vos chaînes, les titres publics et les suggestions YouTube pour faire émerger des mots-clés et des idées testables.">
    <div className="research-form"><input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="ex. automatiser une chaîne YouTube" aria-label="Sujet à rechercher" /><select value={mode} onChange={(event) => setMode(event.target.value as "keywords" | "trends")} aria-label="Type de recherche"><option value="keywords">Mots-clés</option><option value="trends">Tendances</option></select><button className="primary-button" type="button" onClick={() => void runResearch()} disabled={loading}>{loading ? "Recherche…" : "Rechercher"}</button></div>
    <div className="chip-row">{trackedChannels.map((channel) => <button key={channel.channelId} type="button" className={`filter-chip ${selected.includes(channel.channelId) ? "selected" : ""}`} onClick={() => setSelected((current) => current.includes(channel.channelId) ? current.filter((id) => id !== channel.channelId) : [...current, channel.channelId])}>{channel.channelName}</button>)}</div>
    {error ? <div className="workspace-error" role="alert">{error}</div> : null}
    {research ? <ResearchResult research={research} /> : <div className="workspace-hint">Les résultats sont relatifs : fréquence dans l’échantillon, présence récente, chaînes concernées et suggestions publiques. Aucun volume exact n’est affiché.</div>}
  </WorkspaceFrame>;
}

function ResearchResult({ research }: { research: KeywordResearch }) {
  return <div className="research-result"><div className="result-meta">{research.results.length} signaux · {formatDate(research.capturedAt)} · <a href={research.googleTrendsUrl} target="_blank" rel="noreferrer">ouvrir Google Trends ↗</a></div><div className="keyword-grid">{research.results.map((result) => <article className="keyword-card" key={`${result.term}-${result.source}`}><strong>{result.term}</strong><span>{result.trend}</span><small>{result.frequency ? `${result.frequency} occurrence(s) · ${result.channelCount} chaîne(s)` : result.source}</small></article>)}</div><p className="workspace-source">{research.sourceNote}</p></div>;
}

function VideoLab() {
  const [url, setUrl] = useState("");
  const [report, setReport] = useState<VideoAnalysisReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function runAnalysis() {
    setLoading(true); setError(null);
    try { setReport(await analyzeVideo(url)); } catch (reason) { setError(reason instanceof Error ? reason.message : "L’analyse vidéo a échoué."); } finally { setLoading(false); }
  }

  return <WorkspaceFrame eyebrow="LABORATOIRE VIDÉO · 05" title="Comprendre une vidéo, sans la copier." intro="Décortiquez la promesse, la structure et les mécanismes éditoriaux d’une vidéo publique pour créer votre propre version.">
    <div className="research-form"><input value={url} onChange={(event) => setUrl(event.target.value)} placeholder="https://www.youtube.com/watch?v=…" aria-label="URL de la vidéo YouTube" /><button className="primary-button" type="button" onClick={() => void runAnalysis()} disabled={loading || !url.trim()}>{loading ? "Analyse…" : "Analyser la vidéo"}</button></div>
    {error ? <div className="workspace-error" role="alert">{error}</div> : null}
    {report ? <VideoReport report={report} /> : <div className="workspace-hint">Les sous-titres publics sont utilisés lorsqu’ils existent. Sinon, l’application signale que le mode local avec whisper.cpp est nécessaire.</div>}
  </WorkspaceFrame>;
}

function VideoReport({ report }: { report: VideoAnalysisReport }) {
  return <div className="video-report">
    <div className="video-report-top">
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={report.thumbnail} alt="" />
      <div><p className="eyebrow">RAPPORT D’INSPIRATION</p><h2>{report.title}</h2><span>{report.channelName || "Chaîne inconnue"} · {report.transcriptStatus} · {formatCompact(report.views)} vues</span></div>
    </div>
    <div className="report-grid"><div><h3>Structure détectée</h3>{report.structure.map((item) => <div className="report-row" key={`${item.label}-${item.detail}`}><strong>{item.label}</strong><p>{item.detail}</p></div>)}</div><div><h3>Ce qui peut être réutilisé</h3>{report.inspiration.map((item) => <p className="report-note" key={item}>{item}</p>)}<h3>Motifs observés</h3>{report.patterns.map((item) => <p className="report-note" key={item}>{item}</p>)}</div></div>
    {report.transcriptExcerpt ? <details className="transcript-preview"><summary>Voir un extrait de transcription</summary><p>{report.transcriptExcerpt}</p></details> : null}
    <p className="workspace-source">{report.caution}</p>
  </div>;
}

function EmptyState({ text }: { text: string }) { return <div className="workspace-empty">{text}</div>; }
