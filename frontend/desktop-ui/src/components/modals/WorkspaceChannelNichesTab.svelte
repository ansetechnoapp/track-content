<script lang="ts">
  import { untrack } from 'svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import type {
    ChannelNicheBinding,
    NicheLinkRole,
    WorkspaceChannelSummary,
    WorkspacePlatform,
  } from '../../lib/types';

  const ROLE_LABELS: Record<NicheLinkRole, string> = {
    core: 'Cœur',
    adjacent: 'Adjacent',
    experiment: 'Exploration',
  };

  let selectedParentId = $state('');
  let showCreateChannel = $state(false);
  let newChanName = $state('');
  let newChanPlatform = $state<WorkspacePlatform>('youtube');
  let newChanHandle = $state('');
  let newChanExternalId = $state('');
  let newChanSessionId = $state('');

  let newNicheName = $state('');
  let newNicheTopic = $state('');
  let newNicheRole = $state<NicheLinkRole>('adjacent');
  let newNicheShare = $state(20);

  $effect(() => {
    if (!workspaceHub.locked) {
      untrack(() => {
        void workspaceHub.loadBrowserSessions().catch(() => undefined);
      });
    }
  });

  /** Chaînes candidates : toute entrée qui n'est pas déjà rattachée comme sous-niche d'une autre chaîne. */
  const candidateChannels = $derived(
    workspaceHub.channels.filter(
      (channel) => !channel.archived && (channel.parentChannels?.length ?? 0) === 0,
    ),
  );

  $effect(() => {
    if (selectedParentId && candidateChannels.some((c) => c.channelId === selectedParentId)) {
      return;
    }
    const active = workspaceHub.activeChannel;
    const parentFromActive = workspaceHub.primaryParentFor(active);
    const preferred =
      (parentFromActive &&
        candidateChannels.find((c) => c.channelId === parentFromActive.channelId)) ||
      (active && candidateChannels.find((c) => c.channelId === active.channelId && !c.isDefault)) ||
      candidateChannels.find((c) => (c.linkedNiches?.length ?? 0) > 0) ||
      candidateChannels.find((c) => !c.isDefault) ||
      candidateChannels[0];
    if (preferred) {
      selectedParentId = preferred.channelId;
    }
  });

  const selectedParent = $derived(
    candidateChannels.find((c) => c.channelId === selectedParentId) ?? null,
  );

  const linkedMap = $derived.by(() => {
    const map = new Map<string, ChannelNicheBinding>();
    for (const binding of selectedParent?.linkedNiches ?? []) {
      map.set(binding.nicheId, binding);
    }
    return map;
  });

  /** Niches rattachables : toutes les entrées qui ne sont ni la chaîne choisie, ni elles-mêmes des chaînes parentes d'autres niches. */
  const linkableNiches = $derived.by(() => {
    const parentId = selectedParent?.channelId;
    if (!parentId) return [];
    const list = workspaceHub.channels.filter(
      (item) =>
        !item.archived &&
        !item.isDefault &&
        item.channelId !== parentId &&
        (item.linkedNiches?.length ?? 0) === 0,
    );
    return [...list].sort((left, right) => {
      const a = linkedMap.get(left.channelId);
      const b = linkedMap.get(right.channelId);
      if (a && !b) return -1;
      if (!a && b) return 1;
      if (a && b) {
        if (a.isPrimary !== b.isPrimary) return a.isPrimary ? -1 : 1;
        return a.position - b.position;
      }
      return left.name.localeCompare(right.name, 'fr');
    });
  });

  const totalSharePct = $derived(
    (selectedParent?.linkedNiches ?? []).reduce((sum, item) => sum + (item.sharePct || 0), 0),
  );

  function sessionLabel(sessionId: string | null): string {
    if (!sessionId) return 'Sans session';
    return (
      workspaceHub.browserSessions.find((s) => s.id === sessionId)?.name ??
      (sessionId === 'default' ? 'Personnel' : 'Session reliée')
    );
  }

  function run(action: Promise<unknown>): void {
    void action.catch((error: unknown) => {
      workspaceHub.error = error instanceof Error ? error.message : String(error);
    });
  }

  async function toggleLink(niche: WorkspaceChannelSummary): Promise<void> {
    if (!selectedParent) return;
    if (linkedMap.has(niche.channelId)) {
      await workspaceHub.unlinkNiche(selectedParent.channelId, niche.channelId);
    } else {
      const count = selectedParent.linkedNiches?.length ?? 0;
      const defaultRole: NicheLinkRole = count === 0 ? 'core' : count === 1 ? 'adjacent' : 'experiment';
      const defaultShare = count === 0 ? 60 : count === 1 ? 25 : 15;
      await workspaceHub.linkNiche(selectedParent.channelId, niche.channelId, {
        role: defaultRole,
        sharePct: Math.max(0, Math.min(defaultShare, 100 - totalSharePct)),
        isPrimary: count === 0,
      });
    }
  }

  async function updateBinding(
    binding: ChannelNicheBinding,
    patch: { role?: NicheLinkRole; sharePct?: number; isPrimary?: boolean },
  ): Promise<void> {
    if (!selectedParent) return;
    await workspaceHub.linkNiche(selectedParent.channelId, binding.nicheId, {
      role: patch.role ?? binding.role,
      sharePct: patch.sharePct ?? binding.sharePct,
      isPrimary: patch.isPrimary ?? binding.isPrimary,
      notes: binding.notes,
    });
  }

  async function updateParentSession(cefSessionId: string): Promise<void> {
    if (!selectedParent) return;
    await workspaceHub.updateChannel(selectedParent.channelId, {
      cefSessionId: cefSessionId || null,
    });
  }

  async function createPublicationChannel(): Promise<void> {
    if (!newChanName.trim()) return;
    await workspaceHub.createChannel(
      {
        name: newChanName.trim(),
        platform: newChanPlatform,
        externalHandle: newChanHandle.trim() || null,
        externalChannelId: newChanExternalId.trim() || null,
        cefSessionId: newChanSessionId || null,
        accentColor: newChanPlatform === 'tiktok' ? '#EC4899' : '#3B82F6',
      },
      false,
    );
    const created = workspaceHub.channels.find(
      (c) => c.name.toLowerCase() === newChanName.trim().toLowerCase(),
    );
    if (created) selectedParentId = created.channelId;
    newChanName = '';
    newChanHandle = '';
    newChanExternalId = '';
    newChanSessionId = '';
    showCreateChannel = false;
  }

  async function createAndLinkNiche(): Promise<void> {
    if (!selectedParent || !newNicheName.trim()) return;
    const targetName = newNicheName.trim();
    await workspaceHub.createChannel(
      {
        name: targetName,
        nicheTopic: newNicheTopic.trim() || targetName,
        platform: selectedParent.platform,
        targetFormat: selectedParent.targetFormat === '9:16' ? '9:16' : '16:9',
        cefSessionId: selectedParent.cefSessionId,
        externalHandle: selectedParent.externalHandle,
        externalChannelId: selectedParent.externalChannelId,
      },
      false,
    );
    const created = workspaceHub.channels.find(
      (c) => c.name.toLowerCase() === targetName.toLowerCase() && c.channelId !== selectedParent.channelId,
    );
    if (created) {
      const count = selectedParent.linkedNiches?.length ?? 0;
      await workspaceHub.linkNiche(selectedParent.channelId, created.channelId, {
        role: newNicheRole,
        sharePct: Math.max(0, Math.min(newNicheShare, 100)),
        isPrimary: count === 0,
      });
    }
    newNicheName = '';
    newNicheTopic = '';
  }
</script>

<div class="wcn-layout">
  <section class="wcn-card wcn-left">
    <div class="wcn-head-row">
      <h3>Chaînes de publication</h3>
      <button
        type="button"
        class="wcn-btn"
        onclick={() => (showCreateChannel = !showCreateChannel)}
      >
        {showCreateChannel ? 'Fermer' : '+ Chaîne'}
      </button>
    </div>

    {#if showCreateChannel}
      <form
        class="wcn-inline-box"
        onsubmit={(e) => {
          e.preventDefault();
          run(createPublicationChannel());
        }}
      >
        <input bind:value={newChanName} placeholder="Nom de la chaîne (ex. drop tech)" maxlength="80" required />
        <div class="wcn-grid-2">
          <select bind:value={newChanPlatform} aria-label="Plateforme">
            <option value="youtube">YouTube</option>
            <option value="tiktok">TikTok</option>
          </select>
          <input bind:value={newChanHandle} placeholder="@pseudo" maxlength="65" />
        </div>
        <input bind:value={newChanExternalId} placeholder="ID public optionnel (UC…)" maxlength="128" />
        <select bind:value={newChanSessionId} aria-label="Session navigateur">
          <option value="">Aucune session navigateur</option>
          {#each workspaceHub.browserSessions as session (session.id)}
            <option value={session.id}>Session · {session.name}</option>
          {/each}
        </select>
        <button type="submit" class="wcn-btn primary" disabled={workspaceHub.loading || !newChanName.trim()}>
          Créer la chaîne
        </button>
      </form>
    {/if}

    <div class="wcn-channel-list">
      {#each candidateChannels as channel (channel.channelId)}
        {@const nicheCount = channel.linkedNiches?.length ?? 0}
        <button
          type="button"
          class="wcn-channel-item"
          class:active={channel.channelId === selectedParentId}
          onclick={() => (selectedParentId = channel.channelId)}
        >
          <span class="wcn-dot" style={`--dot:${channel.accentColor}`}></span>
          <span class="wcn-channel-meta">
            <strong>{channel.name}</strong>
            <small>
              {channel.platform === 'tiktok' ? 'TikTok' : 'YouTube'}
              {#if channel.externalHandle} · {channel.externalHandle}{/if}
              · {sessionLabel(channel.cefSessionId)}
            </small>
          </span>
          <span class="wcn-pill" class:accent={nicheCount > 0}>
            {nicheCount} {nicheCount > 1 ? 'niches' : 'niche'}
          </span>
        </button>
      {/each}
    </div>
  </section>

  <section class="wcn-card wcn-right">
    {#if selectedParent}
      {@const linkedList = selectedParent.linkedNiches ?? []}
      <header class="wcn-right-head">
        <div>
          <h3>{selectedParent.name} — Niches exploitées</h3>
          <p class="wcn-sub">
            Cochez en 1 clic une ou plusieurs niches pour cette chaîne. La session navigateur et le compte public sont partagés automatiquement.
          </p>
        </div>
        <div class="wcn-session-box">
          <label>
            <span>Session Google / Navigateur</span>
            <select
              value={selectedParent.cefSessionId ?? ''}
              disabled={workspaceHub.loading}
              onchange={(e) => run(updateParentSession(e.currentTarget.value))}
            >
              <option value="">Aucune session</option>
              {#each workspaceHub.browserSessions as session (session.id)}
                <option value={session.id}>{session.name}</option>
              {/each}
            </select>
          </label>
        </div>
      </header>

      <div class="wcn-summary-bar">
        <span class="wcn-pill accent">{linkedList.length} niche(s) reliée(s)</span>
        <span class="wcn-pill" class:warn={totalSharePct > 100}>
          Répartition : {totalSharePct} %
        </span>
        {#if selectedParent.externalHandle}
          <span class="wcn-pill">{selectedParent.externalHandle}</span>
        {/if}
        {#if selectedParent.externalChannelId}
          <span class="wcn-pill mono">{selectedParent.externalChannelId}</span>
        {/if}
      </div>

      <div class="wcn-niche-grid">
        {#each linkableNiches as niche (niche.channelId)}
          {@const binding = linkedMap.get(niche.channelId)}
          {@const otherParents = (niche.parentChannels ?? []).filter((p) => p.channelId !== selectedParent.channelId)}
          <div class="wcn-niche-row" class:linked={Boolean(binding)}>
            <div class="wcn-niche-top">
              <button
                type="button"
                class="wcn-toggle-btn"
                class:linked={Boolean(binding)}
                disabled={workspaceHub.loading}
                onclick={() => run(toggleLink(niche))}
              >
                {binding ? '✓ Reliée' : '+ Relier'}
              </button>
              <div class="wcn-niche-copy">
                <div class="wcn-niche-title">
                  <span class="wcn-dot" style={`--dot:${niche.accentColor}`}></span>
                  <strong>{niche.name}</strong>
                  {#if binding?.isPrimary}
                    <span class="wcn-pill accent">★ Principale</span>
                  {/if}
                </div>
                <small>
                  {niche.nicheTopic || niche.slug} · {niche.projectCount} projet(s)
                  {#if otherParents.length > 0}
                    · aussi sur {otherParents.map((p) => p.channelName).join(', ')}
                  {/if}
                </small>
              </div>
              <button
                type="button"
                class="wcn-btn"
                disabled={workspaceHub.loading || workspaceHub.activeChannel?.channelId === niche.channelId}
                onclick={() => run(workspaceHub.activateChannel(niche.channelId))}
              >
                {workspaceHub.activeChannel?.channelId === niche.channelId ? 'Active' : 'Ouvrir'}
              </button>
            </div>

            {#if binding}
              <div class="wcn-niche-controls">
                <label>
                  <span>Rôle éditorial</span>
                  <select
                    value={binding.role}
                    disabled={workspaceHub.loading}
                    onchange={(e) =>
                      run(updateBinding(binding, { role: e.currentTarget.value as NicheLinkRole }))}
                  >
                    {#each Object.entries(ROLE_LABELS) as [roleId, label] (roleId)}
                      <option value={roleId}>{label}</option>
                    {/each}
                  </select>
                </label>
                <label>
                  <span>Part cible (%)</span>
                  <input
                    type="number"
                    min="0"
                    max="100"
                    step="5"
                    value={binding.sharePct}
                    disabled={workspaceHub.loading}
                    onchange={(e) =>
                      run(
                        updateBinding(binding, {
                          sharePct: Math.max(0, Math.min(100, Number(e.currentTarget.value) || 0)),
                        }),
                      )}
                  />
                </label>
                <button
                  type="button"
                  class="wcn-btn"
                  disabled={workspaceHub.loading || binding.isPrimary}
                  onclick={() => run(updateBinding(binding, { isPrimary: true }))}
                >
                  {binding.isPrimary ? '★ Niche cœur' : 'Définir principale'}
                </button>
              </div>
            {/if}
          </div>
        {/each}
      </div>

      <form
        class="wcn-create-niche"
        onsubmit={(e) => {
          e.preventDefault();
          run(createAndLinkNiche());
        }}
      >
        <strong>+ Créer &amp; relier une nouvelle niche à {selectedParent.name}</strong>
        <div class="wcn-create-row">
          <input
            bind:value={newNicheName}
            placeholder="Nom de la niche (ex. Lore & Théories Manga)"
            maxlength="80"
            required
          />
          <input
            bind:value={newNicheTopic}
            placeholder="Thématique précise"
            maxlength="240"
          />
          <select bind:value={newNicheRole} aria-label="Rôle">
            <option value="core">Cœur</option>
            <option value="adjacent">Adjacent</option>
            <option value="experiment">Exploration</option>
          </select>
          <input
            type="number"
            min="0"
            max="100"
            step="5"
            bind:value={newNicheShare}
            aria-label="Part en pourcentage"
          />
          <button type="submit" class="wcn-btn primary" disabled={workspaceHub.loading || !newNicheName.trim()}>
            Créer &amp; relier
          </button>
        </div>
      </form>
    {:else}
      <p class="wcn-sub">Sélectionnez ou créez une chaîne à gauche pour lui associer ses niches.</p>
    {/if}
  </section>
</div>

<style>
  .wcn-layout {
    display: flex;
    gap: 12px;
    min-height: 0;
    overflow: auto;
    padding: 14px;
  }
  .wcn-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    padding: 14px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--bg-surface);
  }
  .wcn-left { flex: 0 0 270px; }
  .wcn-right { flex: 1; }
  .wcn-head-row,
  .wcn-right-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
  }
  .wcn-card h3 { margin: 0; font-size: 13px; }
  .wcn-sub { margin: 4px 0 0; color: var(--text-muted); font-size: 11px; }
  .wcn-channel-list,
  .wcn-niche-grid {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .wcn-channel-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 9px;
    border: 1px solid var(--border-subtle);
    border-radius: 7px;
    background: var(--bg-panel);
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
  }
  .wcn-channel-item.active {
    border-color: var(--accent);
    background: var(--bg-surface-hover);
  }
  .wcn-channel-meta { flex: 1; min-width: 0; }
  .wcn-channel-meta strong {
    display: block;
    overflow: hidden;
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wcn-channel-meta small,
  .wcn-niche-copy small {
    display: block;
    color: var(--text-muted);
    font-size: 10.5px;
  }
  .wcn-dot {
    width: 8px;
    height: 8px;
    flex: 0 0 auto;
    border-radius: 50%;
    background: var(--dot, var(--accent));
  }
  .wcn-pill {
    display: inline-flex;
    align-items: center;
    padding: 2px 7px;
    border: 1px solid var(--border);
    border-radius: 99px;
    background: var(--bg-panel);
    color: var(--text-secondary);
    font-size: 10px;
    white-space: nowrap;
  }
  .wcn-pill.accent {
    border-color: var(--accent);
    color: var(--text-primary);
  }
  .wcn-pill.warn {
    border-color: var(--warning);
    color: var(--warning);
  }
  .wcn-summary-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .wcn-niche-row {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 9px 10px;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    background: var(--bg-panel);
  }
  .wcn-niche-row.linked {
    border-color: var(--accent);
  }
  .wcn-niche-top {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .wcn-niche-copy { flex: 1; min-width: 0; }
  .wcn-niche-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
  }
  .wcn-niche-controls {
    display: grid;
    grid-template-columns: 1fr 110px auto;
    align-items: end;
    gap: 8px;
    padding-top: 6px;
    border-top: 1px solid var(--border-subtle);
  }
  .wcn-inline-box,
  .wcn-create-niche {
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding: 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg-panel);
    font-size: 11px;
  }
  .wcn-grid-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .wcn-create-row {
    display: grid;
    grid-template-columns: 1.2fr 1.2fr 110px 72px auto;
    gap: 6px;
  }
  .wcn-session-box label,
  .wcn-niche-controls label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    color: var(--text-muted);
    font-size: 10px;
  }
  .wcn-card input,
  .wcn-card select {
    min-width: 0;
    padding: 6px 8px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-surface);
    color: var(--text-primary);
    font: inherit;
    font-size: 11.5px;
  }
  .wcn-btn,
  .wcn-toggle-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 28px;
    padding: 4px 10px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-surface-hover);
    color: var(--text-primary);
    font: inherit;
    font-size: 11px;
    cursor: pointer;
    white-space: nowrap;
  }
  .wcn-btn.primary,
  .wcn-toggle-btn.linked {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--accent-fg);
  }
  button:disabled { opacity: 0.55; cursor: not-allowed; }
  @media (max-width: 780px) {
    .wcn-layout { flex-direction: column; }
    .wcn-left { flex-basis: auto; }
    .wcn-create-row { grid-template-columns: 1fr 1fr; }
  }
</style>
