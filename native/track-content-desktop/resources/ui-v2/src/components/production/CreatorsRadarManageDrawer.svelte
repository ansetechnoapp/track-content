<script lang="ts">
  import { onMount } from 'svelte';
  import { browser } from '../../lib/browser.svelte';
  import { creatorsRadar } from '../../lib/creatorsRadar.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import { normalizeTier, defaultLangForTier, type ReferenceTier } from '../../lib/referenceTiers';

  let {
    mode = 'add',
    onClose,
  }: {
    mode: 'add' | 'manage';
    onClose: () => void;
  } = $props();

  let activeMode = $state<'add' | 'manage'>('add');
  let addTab = $state<'channel' | 'video' | 'tiktok'>('channel');

  let channelInput = $state('');
  let channelTier = $state<ReferenceTier>('local_leaders');
  let videoUrl = $state('');
  let tiktokUrl = $state('');
  let tiktokTitle = $state('');
  let error = $state('');
  let editingId = $state<string | null>(null);
  let editName = $state('');
  let editTier = $state<ReferenceTier>('local_leaders');
  let busy = $state(false);

  /** Vidéo TikTok ouverte dans le Navigateur, lue une seule fois à l’affichage du formulaire. */
  let openedUrl = $state('');

  $effect(() => {
    activeMode = mode;
  });

  function showTikTokForm(): void {
    addTab = 'tiktok';
    const page = browser.snapshot?.pages.find((candidate) => candidate.id === browser.snapshot?.activePageId);
    if (tiktokUrl || !page || !/^https:\/\/(www\.|m\.)?tiktok\.com\/@[^/?#]+\/video\/\d+/.test(page.url)) return;
    openedUrl = page.url;
    tiktokUrl = page.url;
    tiktokTitle = page.title.replace(/\s*\|\s*TikTok\s*$/, '');
  }

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
    };
  });

  /** Ferme le tiroir après un ajout réussi ; sinon le refus reste lisible dans le formulaire. */
  async function submit(value: string, add: (value: string) => Promise<void>): Promise<void> {
    if (!value.trim() || busy || workspaceHub.locked) return;
    busy = true;
    error = '';
    try {
      await add(value.trim());
      onClose();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      busy = false;
    }
  }

  const submitChannel = () =>
    submit(channelInput, (value) =>
      creatorsRadar.addCreator(value, {
        referenceTier: channelTier,
        marketLang: defaultLangForTier(channelTier),
      }),
    );
  const submitVideo = () => submit(videoUrl, (value) => creatorsRadar.addVideoUrl(value));
  const submitTikTok = () =>
    submit(tiktokUrl, (value) => creatorsRadar.pinTikTokUrl(value, tiktokTitle.trim()));

  function startEdit(id: string, name: string, tier: ReferenceTier): void {
    editingId = id;
    editName = name;
    editTier = tier;
  }

  async function saveEdit(id: string): Promise<void> {
    if (!editName.trim() || busy || workspaceHub.locked) return;
    busy = true;
    try {
      await creatorsRadar.updateCreator(id, {
        title: editName.trim(),
        referenceTier: editTier,
        marketLang: defaultLangForTier(editTier),
      });
      editingId = null;
    } finally {
      busy = false;
    }
  }

  async function removeCreator(id: string): Promise<void> {
    if (busy || workspaceHub.locked) return;
    busy = true;
    try {
      await creatorsRadar.removeCreator(id);
    } finally {
      busy = false;
    }
  }

  const tiers: { id: ReferenceTier; label: string }[] = [
    { id: 'local_leaders', label: 'Pôle FR' },
    { id: 'us_vanguard', label: 'Pôle US' },
    { id: 'rising_challengers', label: 'Pôle Croissance' },
  ];
</script>

<div class="cr-drawer-backdrop" role="presentation" onclick={onClose}>
  <aside
    class="cr-drawer"
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    aria-label="Gestion Veille & Radar"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.key === 'Escape' && onClose()}
  >
    <header class="cr-drawer-head">
      <div class="cr-drawer-tabs">
        <button
          type="button"
          class="cr-tab"
          class:active={activeMode === 'add'}
          onclick={() => (activeMode = 'add')}
        >
          + Ajouter
        </button>
        <button
          type="button"
          class="cr-tab"
          class:active={activeMode === 'manage'}
          onclick={() => (activeMode = 'manage')}
        >
          Gérer les chaînes ({creatorsRadar.creators.length})
        </button>
      </div>
      <button type="button" class="btn xs" aria-label="Fermer" onclick={onClose}>✕</button>
    </header>

    <div class="cr-drawer-body">
      {#if activeMode === 'add'}
        <div class="cr-subtabs">
          <button
            type="button"
            class="cr-subtab"
            class:active={addTab === 'channel'}
            onclick={() => (addTab = 'channel')}
          >
            Suivre une chaîne
          </button>
          <button
            type="button"
            class="cr-subtab"
            class:active={addTab === 'video'}
            onclick={() => (addTab = 'video')}
          >
            Coller une URL vidéo
          </button>
          <button
            type="button"
            class="cr-subtab"
            class:active={addTab === 'tiktok'}
            onclick={showTikTokForm}
          >
            Épingler TikTok
          </button>
        </div>

        {#if error}
          <div class="cr-banner error" role="alert">{error}</div>
        {/if}

        {#if addTab === 'channel'}
          <form class="cr-form" onsubmit={(e) => { e.preventDefault(); void submitChannel(); }}>
            <label class="cr-field">
              <span>URL, @handle ou ID chaîne YouTube</span>
              <input
                type="text"
                bind:value={channelInput}
                placeholder="https://youtube.com/@handle ou UC..."
                disabled={workspaceHub.locked}
                required
              />
            </label>
            <label class="cr-field">
              <span>Pôle éditorial</span>
              <select bind:value={channelTier} disabled={workspaceHub.locked}>
                <option value="local_leaders">FR</option>
                <option value="us_vanguard">US</option>
                <option value="rising_challengers">Croissance</option>
              </select>
            </label>
            <button type="submit" class="btn primary sm" disabled={busy || workspaceHub.locked}>
              {busy ? 'Ajout…' : 'Suivre cette chaîne'}
            </button>
          </form>
        {:else if addTab === 'video'}
          <form class="cr-form" onsubmit={(e) => { e.preventDefault(); void submitVideo(); }}>
            <label class="cr-field">
              <span>URL vidéo YouTube</span>
              <input
                type="url"
                bind:value={videoUrl}
                placeholder="https://www.youtube.com/watch?v=..."
                disabled={workspaceHub.locked}
                required
              />
            </label>
            <button type="submit" class="btn primary sm" disabled={busy || workspaceHub.locked}>
              {busy ? 'Import…' : 'Importer la vidéo'}
            </button>
          </form>
        {:else}
          <form class="cr-form" onsubmit={(e) => { e.preventDefault(); void submitTikTok(); }}>
            <label class="cr-field">
              <span>URL de la vidéo TikTok</span>
              <input
                type="url"
                bind:value={tiktokUrl}
                placeholder="https://www.tiktok.com/@compte/video/..."
                disabled={workspaceHub.locked}
                required
              />
              {#if openedUrl && tiktokUrl === openedUrl}
                <small>Page ouverte dans le Navigateur</small>
              {/if}
            </label>
            <label class="cr-field">
              <span>Titre (facultatif)</span>
              <input
                type="text"
                maxlength="300"
                bind:value={tiktokTitle}
                placeholder="TikTok ne fournit pas le titre"
                disabled={workspaceHub.locked}
              />
            </label>
            <button type="submit" class="btn primary sm" disabled={busy || workspaceHub.locked}>
              {busy ? 'Épinglage…' : 'Épingler cette vidéo'}
            </button>
          </form>
        {/if}
      {:else}
        <div class="cr-manage-list">
          {#each tiers as tier (tier.id)}
            {@const group = creatorsRadar.creators.filter((c) => normalizeTier(c.referenceTier) === tier.id)}
            <div class="cr-manage-group">
              <div class="cr-manage-group-title">{tier.label} ({group.length})</div>
              {#if group.length === 0}
                <div class="cr-manage-empty">Aucune chaîne dans ce pôle.</div>
              {:else}
                {#each group as creator (creator.creatorId)}
                  <div class="cr-manage-row">
                    {#if editingId === creator.creatorId}
                      <input type="text" class="cr-inline-input" bind:value={editName} disabled={workspaceHub.locked} />
                      <select class="cr-inline-select" bind:value={editTier} disabled={workspaceHub.locked}>
                        <option value="local_leaders">FR</option>
                        <option value="us_vanguard">US</option>
                        <option value="rising_challengers">Croissance</option>
                      </select>
                      <button type="button" class="btn primary xs" disabled={busy || workspaceHub.locked} onclick={() => void saveEdit(creator.creatorId)}>
                        OK
                      </button>
                      <button type="button" class="btn xs" onclick={() => (editingId = null)}>
                        Annuler
                      </button>
                    {:else}
                      <div class="cr-manage-info">
                        <strong>{creator.title}</strong>
                        {#if creator.title.startsWith('UC')}
                          <span class="cr-id-tag">ID brut</span>
                        {/if}
                        <span class="cr-freshness">
                          {#if creator.platform === 'tiktok'}
                            TikTok · épinglé
                          {:else}
                            {creator.lastSyncedAtMs ? 'Synchro OK' : 'Jamais synchro'}
                          {/if}
                        </span>
                      </div>
                      <div class="cr-manage-actions">
                        <button
                          type="button"
                          class="btn xs"
                          disabled={workspaceHub.locked}
                          onclick={() => startEdit(creator.creatorId, creator.title, normalizeTier(creator.referenceTier))}
                        >
                          Éditer
                        </button>
                        <button
                          type="button"
                          class="btn xs"
                          disabled={busy || workspaceHub.locked}
                          onclick={() => void removeCreator(creator.creatorId)}
                        >
                          Suppr.
                        </button>
                      </div>
                    {/if}
                  </div>
                {/each}
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </aside>
</div>
