<script lang="ts">
  import { voiceStudio } from '../../../lib/voiceStudio.svelte';
  import { bridge } from '../../../lib/ipc';

  let {
    open = $bindable(false),
    onSelectVoice,
  }: {
    open: boolean;
    onSelectVoice?: (voiceId: string) => void;
  } = $props();

  let activeTab = $state<'key' | 'library' | 'design' | 'cloning'>('key');
  let apiKeyInput = $state('');
  let keyMessage = $state<string | null>(null);
  let searchQuery = $state('');
  let genderFilter = $state<'all' | 'F' | 'M'>('all');

  let designMode = $state<'prompted' | 'remixed'>('prompted');
  let baseVoice = $state('Kore');
  let designPrompt = $state('Warm, clear French documentary narrator, natural pacing');
  let sampleText = $state('Bonjour, bienvenue dans ce nouvel épisode.');
  let displayName = $state('Ma voix documentaire');
  let setAsDefault = $state(false);
  let designBusy = $state(false);
  let designSamplePath = $state<string | null>(null);
  let designError = $state<string | null>(null);

  let libraryVoices = $derived.by(() => {
    const ext = voiceStudio.extendedLibrary as { voices?: Array<Record<string, string>> } | null;
    const raw = ext?.voices ?? [];
    const q = searchQuery.trim().toLowerCase();
    return raw
      .filter((v) => {
        const name = (v.name ?? v.voiceId ?? '').toLowerCase();
        const lang = (v.language ?? v.locale ?? '').toLowerCase();
        const gender = (v.gender ?? '').toUpperCase();
        const matchQ = !q || name.includes(q) || lang.includes(q);
        const matchG = genderFilter === 'all' || gender === genderFilter;
        return matchQ && matchG;
      })
      .slice(0, 80);
  });

  async function saveKey() {
    keyMessage = null;
    try {
      await voiceStudio.saveApiKey(apiKeyInput);
      apiKeyInput = '';
      keyMessage = 'Clé AI Studio enregistrée dans Windows Keyring.';
    } catch (e) {
      keyMessage = e instanceof Error ? e.message : String(e);
    }
  }

  async function removeKey() {
    keyMessage = null;
    try {
      await voiceStudio.deleteApiKey();
      keyMessage = 'Clé supprimée du Keyring.';
    } catch (e) {
      keyMessage = e instanceof Error ? e.message : String(e);
    }
  }

  async function runDesign() {
    designBusy = true;
    designError = null;
    try {
      const res = await voiceStudio.designVoice({
        mode: designMode,
        prompt: designPrompt,
        baseVoice: designMode === 'remixed' ? baseVoice : undefined,
        sampleText,
        displayName,
        setAsDefault,
      });
      designSamplePath = res.samplePath ?? null;
    } catch (e) {
      designError = e instanceof Error ? e.message : String(e);
    } finally {
      designBusy = false;
    }
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (open && e.key === 'Escape') open = false;
  }}
/>

{#if open}
  <div class="vl-backdrop" role="dialog" aria-modal="true" aria-label="Studio Voix 0 €">
    <div class="vl-modal">
      <header class="vl-header">
        <div>
          <h3>Studio Voix · 0 € Free Tier</h3>
          <p class="vl-sub">Clé AI Studio, Bibliothèque 2 000+ voix & Voice Design/Remix</p>
        </div>
        <button type="button" class="vl-close" onclick={() => (open = false)}>Fermer</button>
      </header>

      <nav class="vl-tabs">
        <button type="button" class:active={activeTab === 'key'} onclick={() => (activeTab = 'key')}>
          1. Clé AI Studio (0 €)
        </button>
        <button type="button" class:active={activeTab === 'library'} onclick={() => (activeTab = 'library')}>
          2. Bibliothèque 2 000+
        </button>
        <button type="button" class:active={activeTab === 'design'} onclick={() => (activeTab = 'design')}>
          3. Créer & Remixer
        </button>
        <button type="button" class:active={activeTab === 'cloning'} onclick={() => (activeTab = 'cloning')}>
          4. Clonage (V3)
        </button>
      </nav>

      <div class="vl-body">
        {#if activeTab === 'key'}
          <div class="vl-card">
            <p class="vl-info">
              1. Crée une clé gratuite sur Google AI Studio (sans carte bancaire).<br />
              2. Colle-la ci-dessous : elle est stockée dans Windows Keyring pour ce compte.
            </p>
            <div class="vl-status-row">
              <span>Statut :</span>
              <strong>
                {voiceStudio.status.geminiKeyConfigured
                  ? `Configurée (${voiceStudio.status.geminiKeySource} · ${voiceStudio.status.geminiKeyMaskedHint ?? '****'})`
                  : 'Non configurée'}
              </strong>
            </div>
            <div class="vl-row">
              <input
                type="password"
                bind:value={apiKeyInput}
                placeholder="AIzaSy…"
                aria-label="Clé API Google AI Studio"
              />
              <button type="button" class="vl-primary" onclick={saveKey} disabled={!apiKeyInput.trim()}>
                Enregistrer
              </button>
              {#if voiceStudio.status.geminiKeyConfigured}
                <button type="button" class="vl-danger" onclick={removeKey}>Supprimer</button>
              {/if}
            </div>
            {#if keyMessage}
              <p class="vl-msg">{keyMessage}</p>
            {/if}
          </div>
        {:else if activeTab === 'library'}
          <div class="vl-row">
            <input type="text" bind:value={searchQuery} placeholder="Filtrer par nom ou langue…" />
            <select bind:value={genderFilter}>
              <option value="all">Tous genres</option>
              <option value="F">Femme</option>
              <option value="M">Homme</option>
            </select>
            <button
              type="button"
              onclick={() => voiceStudio.loadCatalog(true)}
              disabled={voiceStudio.loadingCatalog}
            >
              {voiceStudio.loadingCatalog ? 'Chargement…' : 'Actualiser (cache 24h)'}
            </button>
          </div>
          <div class="vl-list">
            {#if libraryVoices.length === 0}
              <p class="vl-empty">
                Clique sur Actualiser pour charger la bibliothèque étendue Gemini (nécessite une clé AI Studio).
              </p>
            {:else}
              {#each libraryVoices as v}
                <div class="vl-item">
                  <div>
                    <strong>{v.name ?? v.voiceId}</strong>
                    <span class="vl-meta">{v.language ?? v.locale ?? 'multi'} · {v.gender ?? '-'}</span>
                  </div>
                  <button
                    type="button"
                    onclick={() => {
                      onSelectVoice?.(v.voiceId ?? v.name);
                      open = false;
                    }}
                  >
                    Utiliser
                  </button>
                </div>
              {/each}
            {/if}
          </div>
        {:else if activeTab === 'design'}
          <div class="vl-card">
            <div class="vl-row">
              <label>
                <input type="radio" bind:group={designMode} value="prompted" /> Créer de zéro (Design)
              </label>
              <label>
                <input type="radio" bind:group={designMode} value="remixed" /> Remixer une voix
              </label>
            </div>
            {#if designMode === 'remixed'}
              <label class="vl-field">
                <span>Voix de base</span>
                <select bind:value={baseVoice}>
                  {#each voiceStudio.geminiStudioVoices as v}
                    <option value={v.id}>{v.name} ({v.gender})</option>
                  {/each}
                </select>
              </label>
            {/if}
            <label class="vl-field">
              <span>Nom du profil</span>
              <input type="text" bind:value={displayName} />
            </label>
            <label class="vl-field">
              <span>Description vocale (timbre, âge, cadence)</span>
              <textarea rows="2" bind:value={designPrompt}></textarea>
            </label>
            <label class="vl-field">
              <span>Phrase d'essai FR</span>
              <input type="text" bind:value={sampleText} />
            </label>
            <label class="vl-check">
              <input type="checkbox" bind:checked={setAsDefault} />
              Définir comme voix par défaut de la chaîne
            </label>
            <button type="button" class="vl-primary" onclick={runDesign} disabled={designBusy}>
              {designBusy ? 'Génération…' : 'Générer l’aperçu & enregistrer (0 €)'}
            </button>
            {#if designError}
              <p class="vl-err">{designError}</p>
            {/if}
            {#if designSamplePath}
              <audio controls src={bridge.mediaUrl(designSamplePath)}></audio>
            {/if}
          </div>
        {:else}
          <div class="vl-card">
            <h4>Clonage vocal (Voice Replication) — Différé en Lot V3</h4>
            <p class="vl-info">
              Le clonage vocal requiert un compte API Gemini Tier 1 payant. Par politique stricte 0 €,
              il est désactivé en V1. Utilise <strong>Créer & Remixer</strong> gratuitement en V1.
            </p>
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .vl-backdrop {
    position: fixed;
    inset: 0;
    z-index: 200;
    background: var(--bg-overlay, rgba(0, 0, 0, 0.6));
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  .vl-modal {
    width: min(760px, 100%);
    max-height: 88vh;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    background: var(--bg-surface);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    border-radius: var(--radius-panel);
  }
  .vl-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 14px 18px;
    border-bottom: 1px solid var(--separator);
  }
  .vl-header h3 {
    margin: 0;
    font-size: 1rem;
  }
  .vl-sub {
    margin: 2px 0 0;
    font-size: 0.8rem;
    color: var(--text-secondary);
  }
  .vl-tabs {
    display: flex;
    gap: 6px;
    padding: 10px 18px;
    border-bottom: 1px solid var(--separator);
    background: var(--bg-panel);
  }
  .vl-tabs button {
    padding: 6px 10px;
    border-radius: var(--radius-capsule);
    border: 1px solid var(--separator);
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    font-size: 0.82rem;
  }
  .vl-tabs button.active {
    background: var(--bg-surface);
    color: var(--text-primary);
    border-color: var(--accent);
  }
  .vl-body {
    padding: 16px 18px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .vl-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .vl-row {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }
  .vl-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 0.82rem;
  }
  input,
  select,
  textarea {
    background: var(--bg-panel);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    border-radius: var(--radius-panel);
    padding: 6px 10px;
    font-size: 0.85rem;
  }
  .vl-primary {
    background: var(--accent);
    color: var(--accent-fg);
    border: none;
    border-radius: var(--radius-capsule);
    padding: 7px 14px;
    cursor: pointer;
  }
  .vl-danger {
    background: var(--error-soft);
    color: var(--error);
    border: 1px solid var(--error);
    border-radius: var(--radius-capsule);
    padding: 7px 12px;
    cursor: pointer;
  }
  .vl-close {
    background: transparent;
    color: var(--text-secondary);
    border: 1px solid var(--separator);
    border-radius: var(--radius-capsule);
    padding: 5px 10px;
    cursor: pointer;
  }
  .vl-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 300px;
    overflow-y: auto;
  }
  .vl-item {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 10px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-panel);
  }
  .vl-meta,
  .vl-info,
  .vl-empty {
    font-size: 0.82rem;
    color: var(--text-secondary);
  }
  .vl-err {
    color: var(--error);
    font-size: 0.82rem;
  }
  .vl-msg {
    color: var(--accent);
    font-size: 0.82rem;
  }
</style>
