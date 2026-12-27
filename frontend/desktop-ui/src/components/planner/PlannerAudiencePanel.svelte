<script lang="ts">
  import { untrack } from 'svelte';
  import { analyticsStore, type AudienceOverview, type AudienceSnapshot } from '../../lib/analytics.svelte';
  import { browser } from '../../lib/browser.svelte';
  import { channelPlan } from '../../lib/channelPlan.svelte';
  import { app } from '../../lib/state.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';

  const ABSENT = '—';
  const day = new Intl.DateTimeFormat('fr-FR', { day: 'numeric', month: 'short' });
  const clock = new Intl.DateTimeFormat('fr-FR', { hour: '2-digit', minute: '2-digit' });
  const percent = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 1 });

  let curveVideoId = $state('');
  let curveDurationSec = $state<number | null>(null);

  const channel = $derived(workspaceHub.activeChannel);
  const overview = $derived(analyticsStore.overview);
  const isTikTok = $derived(channel?.platform === 'tiktok');
  const locked = $derived(workspaceHub.locked || analyticsStore.busy);
  const consent = $derived(
    analyticsStore.consent?.channelId === channel?.channelId ? analyticsStore.consent : null,
  );
  const channelSession = $derived(
    browser.snapshot?.sessions.find((session) => session.id === channel?.cefSessionId) ?? null,
  );
  const metrics = $derived(overview?.snapshot ? metricsOf(overview.snapshot, isTikTok) : []);

  /** Vidéos déjà importées, puis celles reliées à un sujet du plan. */
  const curveVideos = $derived.by(() => {
    const videos = new Map(
      (overview?.videos ?? []).map((video) => [
        video.externalVideoId,
        { id: video.externalVideoId, title: video.title || video.externalVideoId, durationSec: video.durationSec },
      ]),
    );
    for (const item of channelPlan.items) {
      const id = item.publishedExternalId;
      if (id && !videos.has(id)) videos.set(id, { id, title: item.title, durationSec: null });
    }
    return [...videos.values()];
  });

  $effect(() => {
    void channel?.channelId;
    void channel?.platform;
    untrack(() => {
      curveVideoId = '';
      curveDurationSec = null;
      void analyticsStore.load();
    });
  });

  function stamp(ms: number): string {
    return `${day.format(ms)} à ${clock.format(ms)}`;
  }

  function subtitle(current: AudienceOverview | null): string {
    const parts = [isTikTok ? 'TikTok' : 'YouTube'];
    if (!current) return parts[0];
    const imported = current.snapshot ? stamp(current.snapshot.capturedAtMs) : null;
    if (isTikTok) {
      if (current.externalHandle) parts.push(current.externalHandle);
      parts.push(imported ? `CSV importé le ${imported}` : 'aucun CSV importé');
    } else if (current.authState === 'not_connected') {
      parts.push('aucun compte connecté');
      if (imported) parts.push(`chiffres du ${imported}`);
    } else {
      if (current.externalHandle) parts.push(current.externalHandle);
      parts.push(imported ? `mis à jour le ${imported}` : 'jamais synchronisé');
    }
    return parts.join(' · ');
  }

  function duration(seconds: number | null): string {
    if (seconds === null) return ABSENT;
    const total = Math.round(seconds);
    const rest = total % 60;
    if (total < 60) return `${total} s`;
    return rest ? `${Math.floor(total / 60)} min ${rest} s` : `${total / 60} min`;
  }

  function share(value: number | null): string {
    return value === null ? ABSENT : `${percent.format(value)} %`;
  }

  function subscribers(snapshot: AudienceSnapshot): string {
    if (snapshot.subscribersGained === null) return ABSENT;
    const net = snapshot.subscribersGained - (snapshot.subscribersLost ?? 0);
    return `${net > 0 ? '+' : net < 0 ? '−' : ''}${Math.abs(net).toLocaleString('fr-FR')}`;
  }

  function metricsOf(snapshot: AudienceSnapshot, tiktok: boolean): Array<{ label: string; value: string }> {
    const views = snapshot.views.toLocaleString('fr-FR');
    const watched = { label: 'Durée moyenne vue', value: duration(snapshot.avgViewDurationSec) };
    const audience = { label: 'Abonnés', value: subscribers(snapshot) };
    const period = snapshot.periodDays ? ` · ${snapshot.periodDays} jours` : '';
    return tiktok
      ? [
          { label: `Vues importées${period}`, value: views },
          { label: 'Médiane des 20 derniers', value: snapshot.medianRecentViews?.toLocaleString('fr-FR') ?? ABSENT },
          watched,
          { label: 'Vue en entier', value: share(snapshot.completionRatePct) },
          audience,
        ]
      : [
          { label: `Vues${period}`, value: views },
          watched,
          { label: 'Part regardée', value: share(snapshot.avgViewPercentage) },
          audience,
          { label: 'CTR miniature', value: share(snapshot.ctrPct) },
        ];
  }

  function chooseCurveVideo(videoId: string): void {
    curveVideoId = videoId;
    const known = curveVideos.find((video) => video.id === videoId)?.durationSec ?? null;
    curveDurationSec = known === null ? null : Math.round(known);
  }

  function importCurve(): void {
    if (!curveVideoId || !curveDurationSec) return;
    void analyticsStore.importTikTokCsv({ videoId: curveVideoId, durationSec: curveDurationSec });
  }

  function openConsentInSession(url: string, sessionId: string): void {
    app.openScreen('browser');
    browser.call('browser.page.open_in_session', { url, sessionId });
  }
</script>

<section class="pcp-island" aria-busy={analyticsStore.loading || analyticsStore.busy}>
  <header class="pcp-island-head">
    <div>
      <h2>Audience de la chaîne</h2>
      <p class="pcp-sub">{subtitle(overview)}</p>
    </div>
    <div class="pcp-audience-actions">
      {#if isTikTok}
        <button type="button" class="pcp-btn primary" disabled={locked} onclick={() => void analyticsStore.importTikTokCsv()}>
          Importer CSV TikTok Studio
        </button>
      {:else if overview?.authState === 'connected'}
        <button type="button" class="pcp-btn primary" disabled={locked} onclick={() => void analyticsStore.syncYouTube()}>
          {analyticsStore.busy ? 'En cours…' : 'Synchroniser'}
        </button>
        <button type="button" class="pcp-btn" disabled={locked} onclick={() => void analyticsStore.syncReach()}>
          Impressions et CTR
        </button>
        <button type="button" class="pcp-btn" disabled={locked} onclick={() => void analyticsStore.disconnectYouTube()}>
          Déconnecter
        </button>
      {:else if overview?.authState === 'reauth_required'}
        <button type="button" class="pcp-btn primary" disabled={locked} onclick={() => void analyticsStore.connectYouTube()}>
          Reconnecter
        </button>
        <button type="button" class="pcp-btn" disabled={locked} onclick={() => void analyticsStore.disconnectYouTube()}>
          Déconnecter
        </button>
      {:else if overview}
        <button type="button" class="pcp-btn primary" disabled={locked} onclick={() => void analyticsStore.connectYouTube()}>
          Connecter YouTube
        </button>
      {/if}
    </div>
  </header>

  {#if analyticsStore.error}
    <div class="pcp-error" role="alert">{analyticsStore.error}</div>
  {/if}

  {#if overview?.authState === 'reauth_required'}
    <div class="pcp-audience-note warn">
      Google demande une nouvelle connexion pour cette chaîne. Les chiffres déjà enregistrés restent affichés.
    </div>
  {/if}

  {#if consent}
    <div class="pcp-audience-note" role="status">
      <span>Google attend ton accord dans le navigateur. Accès en lecture seule aux statistiques.</span>
      <button type="button" class="pcp-btn" onclick={() => app.copyText(consent.authorizeUrl, 'Lien de connexion copié.')}>
        Copier le lien
      </button>
      {#if channelSession}
        <button type="button" class="pcp-btn" onclick={() => openConsentInSession(consent.authorizeUrl, channelSession.id)}>
          Ouvrir dans la session « {channelSession.name} »
        </button>
      {/if}
    </div>
  {/if}

  {#each analyticsStore.warnings as warning (warning)}
    <div class="pcp-audience-note warn">{warning}</div>
  {/each}

  {#if metrics.length > 0}
    <dl class="pcp-audience-metrics">
      {#each metrics as metric (metric.label)}
        <div class="pcp-metric">
          <dt>{metric.label}</dt>
          <dd>{metric.value}</dd>
        </div>
      {/each}
    </dl>
  {/if}

  {#if isTikTok && curveVideos.length > 0}
    <div class="pcp-audience-curve">
      <label for="pcp-curve-video">Courbe de rétention d’une vidéo</label>
      <select
        id="pcp-curve-video"
        value={curveVideoId}
        disabled={locked}
        onchange={(event) => chooseCurveVideo(event.currentTarget.value)}
      >
        <option value="">Choisir une vidéo…</option>
        {#each curveVideos as video (video.id)}
          <option value={video.id}>{video.title}</option>
        {/each}
      </select>
      <input
        type="number"
        min="1"
        max="86400"
        step="0.1"
        placeholder="Durée"
        aria-label="Durée de la vidéo en secondes"
        disabled={locked}
        bind:value={curveDurationSec}
        onkeydown={(event) => event.key === 'Enter' && importCurve()}
      />
      <span>secondes</span>
      <button type="button" class="pcp-btn" disabled={locked || !curveVideoId || !curveDurationSec} onclick={importCurve}>
        Importer la courbe
      </button>
    </div>
  {/if}
</section>
