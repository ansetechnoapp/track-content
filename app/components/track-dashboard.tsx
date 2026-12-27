"use client";

import type { FormEvent } from "react";
import { useEffect, useMemo, useState } from "react";
import type { Video } from "../domain/channel";
import type { ContentIdea } from "../domain/ideas";
import type { Platform } from "../domain/platform";
import type { ChangeEvent } from "../lib/change-events";
import {
  formatAge,
  formatCompact,
  formatDate,
  formatDuration,
  formatInteger,
  formatSubscribers,
} from "../features/tracking/formatters";
import { useChannelTracker } from "../features/tracking/use-channel-tracker";
import NicheLab from "./niche-lab";
import { ChannelNichesCell } from "./channel-niche-linker";
import InsightWorkspace, { type WorkspaceView } from "./insight-workspace";
import type { ChannelAuditResponse } from "../features/insights/api-client";
import { useAlertsQuery, useChannelAuditQuery, useMarkAlertsReadMutation, useUpdateTrackedChannelMutation } from "../store/api";

export default function TrackDashboard({ basePath = "/v1" }: { basePath?: "/v1" | "/v2" }) {
  const { data, history, trackedChannels, channelUrl, setChannelUrl, loading, message, refresh, reloadWatchlist } =
    useChannelTracker();
  const [view, setView] = useState<WorkspaceView>("watchlist");
  const [studioSeed, setStudioSeed] = useState<ContentIdea | null>(null);
  const [cronDegradedPlatforms, setCronDegradedPlatforms] = useState<string[]>([]);
  const activePlatform: Platform = data.platform || "youtube";
  const { data: audit } = useChannelAuditQuery(
    { channelId: data.channelId, platform: activePlatform },
    { skip: !data.channelId },
  );
  const { data: alerts = [] } = useAlertsQuery();
  const [markAlertsReadMutation] = useMarkAlertsReadMutation();

  useEffect(() => {
    const syncViewFromUrl = () => {
      const requestedView = new URLSearchParams(window.location.search).get("view");
      const validViews: WorkspaceView[] = ["watchlist", "compare", "research", "ideas", "video", "capture", "speech", "editor", "studio"];
      if (requestedView && validViews.includes(requestedView as WorkspaceView)) {
        setView(requestedView as WorkspaceView);
      }
    };

    syncViewFromUrl();
    window.addEventListener("popstate", syncViewFromUrl);
    return () => window.removeEventListener("popstate", syncViewFromUrl);
  }, []);

  useEffect(() => {
    let active = true;
    void fetch("/api/watch", { cache: "no-store" })
      .then((res) => (res.ok ? res.json() : null))
      .then((raw: unknown) => {
        const payload = raw as { cronHealth?: { status?: string; degradedPlatforms?: string[] } } | null;
        if (!active || !payload?.cronHealth) return;
        if (payload.cronHealth.status === "degraded" && Array.isArray(payload.cronHealth.degradedPlatforms)) {
          setCronDegradedPlatforms(payload.cronHealth.degradedPlatforms);
        } else {
          setCronDegradedPlatforms([]);
        }
      })
      .catch(() => undefined);
    return () => { active = false; };
  }, []);

  function navigateToView(nextView: WorkspaceView) {
    setView(nextView);
    const url = new URL(window.location.href);
    if (nextView === "watchlist") url.searchParams.delete("view");
    else url.searchParams.set("view", nextView);
    window.history.pushState({ view: nextView }, "", `${url.pathname}${url.search}${url.hash}`);
  }

  const chart = useMemo(() => {
    const values = history.length
      ? history.map((item) => item.subscriberCount ?? 0)
      : [data.subscriberCount ?? 0];
    const max = Math.max(...values, 1);
    return values.map((value, index) => ({
      height: Math.max(14, (value / max) * 100),
      label: history[index] ? formatDate(history[index].capturedAt) : `J-${values.length - index}`,
    }));
  }, [data.subscriberCount, history]);

  function submitChannel(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void refresh(channelUrl);
  }

  return (
    <main className={`app-shell workspace-${view}`}>
      <aside className="app-sidebar">
        <header className="topbar">
          <div className="brand-lockup"><span className="brand-mark">◒</span><span>TRACK / CONTENT</span></div>
          <div className="topbar-meta"><span className="status-dot" /> Système actif</div><a className="version-switch-button" href="/v2">Ouvrir V2 <span aria-hidden="true">→</span></a>
        </header>
        <div className="sidebar-intro"><span className="sidebar-kicker">ESPACE DE TRAVAIL</span><strong>Veille créateur</strong><small>Suivez les signaux publics de vos références.</small></div>
        <nav className="workspace-nav" aria-label="Espaces de travail">
          <WorkspaceTab basePath={basePath} view="watchlist" active={view === "watchlist"} onNavigate={navigateToView}>Watchlist</WorkspaceTab>
          <WorkspaceTab basePath={basePath} view="compare" active={view === "compare"} onNavigate={navigateToView}>Comparaison</WorkspaceTab>
          <WorkspaceTab basePath={basePath} view="research" active={view === "research"} onNavigate={navigateToView}>Recherche</WorkspaceTab>
          <WorkspaceTab basePath={basePath} view="ideas" active={view === "ideas"} onNavigate={navigateToView}>Bibliothèque</WorkspaceTab>
          <a className="workspace-tab" href="/v3">Arbre de pensée</a>
          <WorkspaceTab basePath={basePath} view="video" active={view === "video"} onNavigate={navigateToView}>Laboratoire vidéo</WorkspaceTab>
          <WorkspaceTab basePath={basePath} view="capture" active={view === "capture"} onNavigate={navigateToView}>Captures vidéo</WorkspaceTab>
          <WorkspaceTab basePath={basePath} view="speech" active={view === "speech"} onNavigate={navigateToView}>Nettoyeur audio</WorkspaceTab>
          <WorkspaceTab basePath={basePath} view="editor" active={view === "editor"} onNavigate={navigateToView}>Éditeur vertical</WorkspaceTab>
          <WorkspaceTab basePath={basePath} view="studio" active={view === "studio"} onNavigate={navigateToView}>Studio</WorkspaceTab>
        </nav>
        <div className="sidebar-footer"><span className="status-dot" /> Données publiques uniquement <small>Pas de clé API · local</small></div>
      </aside>

      <div className="app-content">
        <div className="content-topline"><span>TABLEAU DE BORD</span><span className="content-topline-status"><span className="status-dot" /> Actualisation locale · 07:00</span></div>
        {cronDegradedPlatforms.length > 0 ? (
          <div className="workspace-error" role="alert">
            Veille dégradée ({cronDegradedPlatforms.join(", ")}) : deux exécutions planifiées consécutives n’ont ingéré aucun contenu malgré des chaînes vérifiées. Vérifiez la structure des pages publiques.
          </div>
        ) : null}
        {view !== "watchlist" ? <InsightWorkspace view={view} trackedChannels={trackedChannels} studioSeed={studioSeed} onUseIdea={(idea) => { setStudioSeed(idea); setView("studio"); }} /> : null}
        {view === "watchlist" ? <div className="watchlist-workspace">

      <section className="hero-grid">
        <div className="hero-copy">
          <p className="eyebrow">DOSSIER DE SURVEILLANCE · 01</p>
          <h1>Comprendre une chaîne, <em>dans le temps.</em></h1>
          <p className="hero-lede">Un poste de veille gratuit pour lire les signaux publics d’une chaîne YouTube, comparer ses publications et garder une trace de sa trajectoire.</p>
          <form className="channel-form" onSubmit={submitChannel}>
            <label htmlFor="channel-url">Profil YouTube ou TikTok à analyser</label>
            <div className="input-row">
              <input id="channel-url" type="url" value={channelUrl} onChange={(event) => setChannelUrl(event.target.value)} placeholder="https://www.youtube.com/@nom ou https://www.tiktok.com/@nom" />
              <button type="submit" disabled={loading}>{loading ? "Lecture…" : "Actualiser"}</button>
            </div>
          </form>
          <div className="live-note" aria-live="polite"><span className="live-pulse" /> {message}</div>
        </div>

        <div className="channel-identity panel">
          <div className="identity-top">
            {/* External YouTube thumbnails stay native to avoid a paid/extra image pipeline. */}
            {data.avatar ? <>
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img src={data.avatar} alt={`Logo de ${data.name}`} />
            </> : <span className="identity-avatar-placeholder" aria-hidden="true">◒</span>}
            <div><span className="channel-kicker">PROFIL SUIVI · {activePlatform.toUpperCase()}</span><h2>{data.name}</h2><p>{data.handle} · {data.country}</p></div>
            <a className="external-arrow" href={data.url} target="_blank" rel="noreferrer" aria-label="Ouvrir la chaîne YouTube">↗</a>
          </div>
          <p className="identity-description">{data.description || "Aucune description publique."}</p>
          <div className="identity-footer"><span>Créée le {formatDate(data.joinedDate)}</span><span className="verified-pill">PUBLIC</span></div>
        </div>
      </section>

      <WatchlistPanel channels={trackedChannels} activeChannelId={data.channelId} onSelect={(channel) => { setChannelUrl(channel.channelUrl); void refresh(channel.channelUrl); }} onReload={reloadWatchlist} />

      <AlertPanel events={alerts} onRead={async () => { await markAlertsReadMutation({ ids: alerts.map((event) => event.id) }).unwrap(); }} />

      <section className="metrics-grid" aria-label="Indicateurs principaux">
        <Metric label="Abonnés" value={formatSubscribers(data.subscribers)} detail="compteur public arrondi" accent="lime" />
        <Metric label="Vidéos publiées" value={formatInteger(data.videoCount)} detail="total déclaré par YouTube" accent="peach" />
        <Metric label="Vues cumulées" value={formatCompact(data.totalViews)} detail="sur l’ensemble de la chaîne" accent="blue" />
        <Metric label="Cadence récente" value={`${data.postsLast30Days} / 30 j`} detail={data.postingFrequency || (data.lastUploadAt ? `dernier dépôt ${formatDate(data.lastUploadAt)}` : "à calculer")} accent="lavender" />
      </section>

      <NicheLab trackedChannels={trackedChannels} />

      <section className="content-grid">
        <div className="main-column">
          <div className="section-heading"><div><p className="eyebrow">LECTURE DES SIGNAUX</p><h2>Performance des publications</h2></div><span className="sample-badge">ÉCHANTILLON · {data.performance.sampleSize} vidéos</span></div>
          <div className="performance-grid">
            <PerformanceItem label="Vues moyennes" value={formatInteger(data.performance.averageViews)} tone="violet" />
            <PerformanceItem label="Likes moyens" value={formatInteger(data.performance.averageLikes)} tone="orange" />
            <PerformanceItem label="Taux de like" value={data.performance.likeRate === null ? "—" : `${data.performance.likeRate.toFixed(1)} %`} tone="green" />
            <PerformanceItem label="Commentaires" value={data.performance.averageComments === null ? "N/D" : formatInteger(data.performance.averageComments)} tone="blue" />
          </div>
          {audit ? <ChannelAuditPanel audit={audit} /> : null}
          <div className="subsection-heading"><h3>Dernières publications</h3><span>flux RSS public · stats live partielles</span></div>
          <div className="video-list">{data.videos.map((video) => <VideoRow key={video.id} video={video} />)}</div>
          <div className="topics-panel panel">
            <div><p className="eyebrow">CARTE ÉDITORIALE</p><h3>Thématiques dominantes</h3></div>
            <div className="topic-cloud">{data.themes.map((theme) => <span key={theme}>{theme}</span>)}</div>
            <div className="keyword-block"><strong>Mots-clés publics</strong><p>{data.keywords.slice(0, 10).join(" · ") || "Aucun mot-clé public détecté."}</p></div>
            <p className="muted-copy">Déduites des titres, descriptions et mots-clés publics récents. Elles donnent une direction de contenu, pas une classification officielle.</p>
          </div>
        </div>

        <aside className="side-column">
          <section className="panel trajectory-panel">
            <div className="section-heading compact-heading"><div><p className="eyebrow">HISTORIQUE</p><h3>Trajectoire abonnés</h3></div><span className="history-count">{history.length} capture{history.length > 1 ? "s" : ""}</span></div>
            <div className="bar-chart" aria-label="Évolution des abonnés">{chart.map((bar, index) => <div className="bar-column" key={`${bar.label}-${index}`}><div className="bar-track"><div className="bar-fill" style={{ height: `${bar.height}%` }} /></div><span>{bar.label}</span></div>)}</div>
            <div className="chart-caption"><strong>{formatCompact(data.subscriberCount)}</strong><span>dernière mesure</span></div>
            <p className="muted-copy">Chaque actualisation enregistre un instantané local. La tendance devient lisible à mesure que le suivi s’accumule.</p>
          </section>
          <section className="panel links-panel">
            <div className="section-heading compact-heading"><div><p className="eyebrow">ÉCOSYSTÈME</p><h3>Liens publics</h3></div><span className="link-count">{data.links.length}</span></div>
            <div className="link-list">{data.links.slice(0, 6).map((link) => <a href={link.url} key={`${link.label}-${link.url}`} target="_blank" rel="noreferrer"><span><strong>{link.label}</strong><small>{link.source ?? "Source publique"}</small></span><span>↗</span></a>)}</div>
          </section>
          <section className="note-card"><span className="note-icon">i</span><div><strong>À propos des commentaires</strong><p>YouTube n’expose pas systématiquement le total des commentaires dans ses pages publiques non authentifiées. Le tableau le signale en N/D au lieu d’inventer une valeur.</p></div></section>
        </aside>
      </section>

      <footer className="footer"><span>TRACK / CONTENT · veille YouTube gratuite</span><span>{data.sourceNote}</span></footer>
        </div> : null}
      </div>
    </main>
  );
}

function WorkspaceTab({ basePath, view, active, onNavigate, children }: { basePath: "/v1" | "/v2"; view: WorkspaceView; active: boolean; onNavigate: (view: WorkspaceView) => void; children: string }) {
  const href = view === "watchlist" ? basePath : `${basePath}?view=${view}`;
  return <a className={`workspace-tab ${active ? "active" : ""}`} href={href} onClick={(event) => { event.preventDefault(); onNavigate(view); }} aria-current={active ? "page" : undefined}>{children}</a>;
}

function WatchlistPanel({ channels, activeChannelId, onSelect, onReload }: { channels: Array<{ platform: Platform; channelId: string; channelName: string; channelUrl: string; groupName: string | null; lastTrackedAt: string | null; lastError: string | null; enabled: boolean }>; activeChannelId: string; onSelect: (channel: { channelUrl: string }) => void; onReload: () => Promise<void> }) {
  const [updateTrackedChannel] = useUpdateTrackedChannelMutation();
  const [editingId, setEditingId] = useState<string | null>(null);
  const [groupName, setGroupName] = useState("");
  const [saving, setSaving] = useState(false);

  async function saveGroup(channelId: string) {
    setSaving(true);
    try {
      const channel = channels.find((item) => item.channelId === channelId);
      if (!channel) return;
      await updateTrackedChannel({ channelId, platform: channel.platform, groupName }).unwrap();
      setEditingId(null);
      await onReload();
    } finally { setSaving(false); }
  }

  return <section className="watchlist-panel panel" aria-labelledby="watchlist-title"><div className="section-heading compact-heading"><div><p className="eyebrow">WATCHLIST · 01</p><h3 id="watchlist-title">Profils sauvegardés</h3></div><span className="history-count">{channels.length} profil{channels.length > 1 ? "s" : ""}</span></div><div className="watchlist-list">{channels.map((channel) => <div key={`${channel.platform}-${channel.channelId}`} className={`watchlist-row ${channel.channelId === activeChannelId ? "active" : ""}`} style={{ flexWrap: "wrap" }}><button className="watchlist-select" type="button" onClick={() => onSelect(channel)}><span className="watchlist-status" /><span><strong>{channel.channelName}</strong><small>{channel.platform.toUpperCase()} · {channel.groupName || "Sans groupe"} · {channel.lastTrackedAt ? `actualisée ${formatTrackedAge(channel.lastTrackedAt)}` : "jamais actualisée"}</small></span><span className="watchlist-error">{channel.lastError || "↗"}</span></button>{editingId === channel.channelId ? <div className="watchlist-edit"><input value={groupName} onChange={(event) => setGroupName(event.target.value)} placeholder="Groupe" aria-label={`Groupe de ${channel.channelName}`} /><button type="button" onClick={() => void saveGroup(channel.channelId)} disabled={saving}>OK</button></div> : <button className="watchlist-edit-trigger" type="button" onClick={() => { setEditingId(channel.channelId); setGroupName(channel.groupName || ""); }}>Classer</button>}<ChannelNichesCell channel={channel} /></div>)}</div>{!channels.length ? <p className="muted-copy">Analysez un profil pour l’ajouter à votre espace privé.</p> : null}<button className="text-button" type="button" onClick={() => void onReload()}>Actualiser la watchlist</button></section>;
}

function formatTrackedAge(value: string): string {
  const days = Math.max(0, Math.floor((Date.now() - new Date(value).getTime()) / 86400000));
  return days === 0 ? "aujourd’hui" : `il y a ${days} j`;
}

function Metric({ label, value, detail, accent }: { label: string; value: string; detail: string; accent: string }) {
  return <article className={`metric-card ${accent}`}><span className="metric-label">{label}</span><strong>{value}</strong><span className="metric-detail">{detail}</span></article>;
}

function AlertPanel({ events, onRead }: { events: ChangeEvent[]; onRead: () => Promise<void> }) {
  if (!events.length) return null;
  return <section className="alert-panel panel" aria-labelledby="alert-panel-title"><div className="section-heading compact-heading"><div><p className="eyebrow">ÉVOLUTION · ALERTES</p><h3 id="alert-panel-title">Nouveaux signaux</h3></div><button className="text-button" type="button" onClick={() => void onRead()}>Marquer comme lues</button></div><div className="alert-list">{events.slice(0, 6).map((event) => <article className="alert-row" key={event.id}><span className={`alert-dot alert-${event.kind}`} /><div><strong>{event.title}</strong><p>{event.profileName} · {event.detail}</p><small>{formatDate(event.createdAt)}</small></div></article>)}</div></section>;
}

function ChannelAuditPanel({ audit }: { audit: ChannelAuditResponse }) {
  const data = audit.audit;
  return <section className="audit-panel panel" aria-labelledby="audit-panel-title"><div className="section-heading compact-heading"><div><p className="eyebrow">AUDIT CONCURRENTIEL · {audit.platform.toUpperCase()}</p><h3 id="audit-panel-title">Lecture de {audit.channelName}</h3></div><span className="fit-badge">{data.shortShare === null ? "formats partiels" : `${data.shortShare}% courts`}</span></div><div className="audit-metric-grid"><span><strong>{data.titleAverageLength ?? "—"}</strong> longueur moyenne des titres</span><span><strong>{data.titleQuestionShare}%</strong> titres en question</span><span><strong>{formatCompact(data.medianViews)}</strong> vues médianes</span><span><strong>{data.viewsPerSubscriber === null ? "—" : `${data.viewsPerSubscriber}%`}</strong> vues / abonnés</span></div><div className="audit-columns"><div><strong>Thèmes et termes</strong><p>{[...data.recentThemes.slice(0, 3), ...data.repeatedTerms.slice(0, 3)].join(" · ") || "À préciser"}</p></div><div><strong>Opportunités</strong>{(data.opportunities || ["Comparer plusieurs périodes avant de conclure."]).map((item) => <p key={item}>{item}</p>)}</div></div><p className="workspace-source">{audit.sourceNote}</p></section>;
}

function PerformanceItem({ label, value, tone }: { label: string; value: string; tone: string }) {
  return <div className={`performance-item ${tone}`}><span>{label}</span><strong>{value}</strong></div>;
}

function VideoRow({ video }: { video: Video }) {
  return <a className="video-row" href={video.url} target="_blank" rel="noreferrer">
    {video.thumbnail ? <>
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={video.thumbnail} alt="" />
    </> : <span className="video-thumbnail-placeholder" aria-hidden="true">▶</span>}
    <div className="video-main"><h4>{video.title}</h4><span>{formatDate(video.publishedAt)} · {formatAge(video.publishedAt)}{video.isShort ? " · Short" : ""}{video.durationSeconds ? ` · ${formatDuration(video.durationSeconds)}` : ""}</span></div>
    <div className="video-stat"><strong>{formatCompact(video.views)}</strong><span>vues</span></div>
    <div className="video-stat"><strong>{formatCompact(video.likes)}</strong><span>likes</span></div>
    <div className="video-stat comment-stat"><strong>{video.comments === null ? "—" : formatCompact(video.comments)}</strong><span>com.</span></div>
    <span className="video-arrow">↗</span>
  </a>;
}
