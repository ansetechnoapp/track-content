<script lang="ts">
  import type { MotionUiPayload } from '../../lib/motion.svelte';

  type MotionSequence = { key: string; title: string; family: string; duration: number; description: string };
  type MotionAsset = { storage_ref: string; name: string; sha256: string; size_bytes: number };
  type MotionSceneDraft = {
    values: Record<string, string>;
    duration: number;
    style_variant: number;
    palette_index: number;
    font: string;
    background_mode: string;
    background_color: string;
    accent_color: string;
    secondary_color: string;
    animation_mode: string;
    intensity: number;
    transparent: boolean;
    image?: MotionAsset | null;
    video?: MotionAsset | null;
    audio?: MotionAsset | null;
  };
  type MotionSnapshot = {
    schema_version: number;
    project_id: string;
    selected_key: string;
    montage: string[];
    format: string;
    active_view: string;
    drafts: Record<string, MotionSceneDraft>;
  };
  type FieldDef = { key: string; label: string; multiline: boolean };
  type Props = {
    data: MotionUiPayload;
    busy?: boolean;
    error?: string | null;
    onSave(snapshot: unknown): void;
    onAction(method: string, params?: Record<string, unknown>): Promise<unknown>;
    onRefresh(): void;
  };

  let { data, busy = false, error = null, onSave, onAction, onRefresh }: Props = $props();

  const ITEM_KEYS = ['steps', 'steps-timeline', 'revealed-list', 'checklist', 'agenda', 'journey'];
  const VERSUS_KEYS = ['versus', 'versus-split'];
  const VALUE_KEYS = [
    'animated-stat', 'stats-chain', 'followers', 'goal', 'retention', 'countdown', 'suspense', 'drumroll',
  ];
  const HANDLE_KEYS = [
    'lower-third', 'subscribe', 'subscribe-reminder', 'notification-youtube', 'notification-instagram',
    'notification-tiktok', 'notification-x',
  ];
  const AUTHOR_KEYS = ['quote', 'quiz', 'audience-question', 'testimonial'];

  function fieldsFor(key: string): FieldDef[] {
    const fields: FieldDef[] = [
      { key: 'eyebrow', label: 'Surtitre', multiline: false },
      { key: 'headline', label: 'Titre principal', multiline: false },
      { key: 'support', label: 'Sous-titre', multiline: false },
    ];
    if (key === 'house-5s-pro') {
      fields.push({ key: 'label', label: 'Badge de scène', multiline: false });
      fields.push({ key: 'character', label: 'Personnage · emoji ou nom', multiline: false });
    }
    if (ITEM_KEYS.includes(key)) fields.push({ key: 'items', label: 'Éléments · un par ligne', multiline: true });
    if (VERSUS_KEYS.includes(key)) {
      fields.push({ key: 'left', label: 'Libellé gauche', multiline: false });
      fields.push({ key: 'right', label: 'Libellé droite', multiline: false });
      fields.push({ key: 'leftValue', label: 'Valeur gauche', multiline: false });
      fields.push({ key: 'rightValue', label: 'Valeur droite', multiline: false });
    }
    if (VALUE_KEYS.includes(key)) {
      fields.push({ key: 'value', label: 'Valeur / chiffre', multiline: false });
      fields.push({ key: 'label', label: 'Légende', multiline: false });
    }
    if (HANDLE_KEYS.includes(key)) {
      fields.push({ key: 'handle', label: 'Nom / identifiant', multiline: false });
      fields.push({ key: 'cta', label: 'Action', multiline: false });
    }
    if (AUTHOR_KEYS.includes(key)) fields.push({ key: 'author', label: 'Auteur / réponse', multiline: false });
    return fields;
  }

  function cloneSnapshot(value: unknown): MotionSnapshot | null {
    if (!value || typeof value !== 'object') return null;
    const copy = JSON.parse(JSON.stringify(value)) as MotionSnapshot;
    if (!copy.drafts || typeof copy.drafts !== 'object') copy.drafts = {};
    if (!Array.isArray(copy.montage)) copy.montage = [];
    return copy;
  }

  function payloadValue(key: string): unknown {
    return (data as unknown as Record<string, unknown>)[key];
  }

  function payloadText(key: string): string | null {
    const value = payloadValue(key);
    return typeof value === 'string' && value.length > 0 ? value : null;
  }

  let snapshot = $state<MotionSnapshot | null>(null);
  let dirty = $state(false);
  let search = $state('');
  let family = $state('');

  $effect(() => {
    const raw = data.snapshot;
    snapshot = cloneSnapshot(raw);
    dirty = false;
  });

  let sequences = $derived(data.sequenceCatalog?.sequences ?? []);
  let families = $derived([...new Set(sequences.map((item) => item.family))].sort());
  let filtered = $derived(
    sequences.filter((item) => {
      if (family && item.family !== family) return false;
      const needle = search.trim().toLowerCase();
      if (!needle) return true;
      return (
        item.title.toLowerCase().includes(needle) ||
        item.key.toLowerCase().includes(needle) ||
        item.description.toLowerCase().includes(needle)
      );
    }),
  );
  let selectedKey = $derived(snapshot?.selected_key ?? '');
  let selectedSequence = $derived(sequences.find((item) => item.key === selectedKey) ?? null);
  let selectedDraft = $derived(snapshot && selectedKey ? (snapshot.drafts[selectedKey] ?? null) : null);
  let aspect = $derived((snapshot?.format ?? '9:16').replace(':', ' / '));
  let totalDuration = $derived(
    (snapshot?.montage ?? []).reduce((sum, key) => {
      const draft = snapshot?.drafts[key];
      const item = sequences.find((candidate) => candidate.key === key);
      return sum + (draft?.duration ?? item?.duration ?? 0);
    }, 0),
  );
  let notice = $derived(payloadText('notice'));
  let ioError = $derived(payloadText('ioError'));
  let lastExportPath = $derived(payloadText('lastExportPath'));
  let preflightReady = $derived(payloadValue('sequencePreflight') !== null && payloadValue('sequencePreflight') !== undefined);

  function touch(): void {
    dirty = true;
  }

  function valueOf(draft: MotionSceneDraft, key: string): string {
    return draft.values[key] ?? '';
  }

  function setValue(draft: MotionSceneDraft, key: string, value: string): void {
    draft.values[key] = value;
    touch();
  }

  function applyPalette(draft: MotionSceneDraft, index: number): void {
    const palette = data.sequenceCatalog?.palettes?.[index];
    draft.palette_index = index;
    if (palette) {
      draft.background_color = palette.background;
      draft.accent_color = palette.colors[0] ?? draft.accent_color;
      draft.secondary_color = palette.colors[3] ?? palette.colors[1] ?? draft.secondary_color;
    }
    touch();
  }

  async function selectSequence(key: string): Promise<void> {
    if (data.readOnly || busy) return;
    if (!snapshot) return;
    if (!snapshot.drafts[key]) {
      try {
        await onAction('motion.sequence.reset_scene', { key });
      } catch {
        return;
      }
    }
    if (!snapshot) return;
    if (!snapshot.drafts[key]) return;
    snapshot.selected_key = key;
    snapshot.active_view = 'editor';
    touch();
  }

  function saveSnapshot(): void {
    if (!snapshot || !snapshot.selected_key) return;
    onSave(snapshot);
    dirty = false;
  }

  async function resetSelected(): Promise<void> {
    if (!selectedKey) return;
    await onAction('motion.sequence.reset_scene', { key: selectedKey });
    dirty = false;
  }

  function setFormat(format: string): void {
    if (!snapshot) return;
    snapshot.format = format;
    touch();
  }

  function addToMontage(): void {
    if (!snapshot || !selectedKey || snapshot.montage.length >= 100) return;
    snapshot.montage.push(selectedKey);
    touch();
  }

  function moveInMontage(index: number, offset: number): void {
    if (!snapshot) return;
    const target = index + offset;
    if (target < 0 || target >= snapshot.montage.length) return;
    const items = [...snapshot.montage];
    const [item] = items.splice(index, 1);
    items.splice(target, 0, item);
    snapshot.montage = items;
    touch();
  }

  function removeFromMontage(index: number): void {
    if (!snapshot) return;
    snapshot.montage = snapshot.montage.filter((_, position) => position !== index);
    touch();
  }

  async function runAction(method: string): Promise<void> {
    if (!snapshot?.selected_key) return;
    if (dirty) saveSnapshot();
    try {
      await onAction(method);
    } catch {
      /* l'erreur est exposée par le store Motion */
    }
  }
</script>

<div class="sequences-view">
  {#if data.readOnly}
    <div class="seq-banner muted">Sélectionnez un projet natif pour éditer les séquences Motion.</div>
  {/if}
  {#if error || data.error}
    <div class="seq-banner error" role="alert">
      <span>{error ?? data.error}</span>
      <button class="btn sm" onclick={onRefresh}>Recharger</button>
    </div>
  {/if}
  {#if ioError}
    <div class="seq-banner warn" role="alert">{ioError}</div>
  {/if}
  {#if notice}
    <div class="seq-banner ok">{notice}</div>
  {/if}

  <div class="seq-layout">
    <aside class="seq-column seq-catalog" aria-label="Catalogue des séquences">
      <header>
        <div class="panel-eyebrow">Catalogue</div>
        <h2>Séquences · {sequences.length}</h2>
      </header>
      <input class="seq-search" type="search" placeholder="Rechercher une séquence…" bind:value={search} aria-label="Rechercher une séquence" />
      <label class="seq-family">
        <span>Famille</span>
        <select bind:value={family}>
          <option value="">Toutes les familles</option>
          {#each families as item (item)}
            <option value={item}>{item}</option>
          {/each}
        </select>
      </label>
      <ul class="seq-list">
        {#each filtered as item (item.key)}
          <li>
            <button class:active={item.key === selectedKey} onclick={() => void selectSequence(item.key)} disabled={busy || data.readOnly}>
              <strong>{item.title}</strong>
              <span>{item.family} · {item.duration} s</span>
              <small>{item.description}</small>
            </button>
          </li>
        {/each}
        {#if filtered.length === 0}
          <li class="seq-empty">Aucune séquence ne correspond à ce filtre.</li>
        {/if}
      </ul>
    </aside>

    <section class="seq-column seq-editor" aria-label="Éditeur de séquence">
      <div class="seq-toolbar">
        <div class="seq-formats" role="group" aria-label="Format">
          {#each data.sequenceCatalog?.formats ?? [] as format (format)}
            <button class:active={snapshot?.format === format} onclick={() => setFormat(format)} disabled={!snapshot}>{format}</button>
          {/each}
        </div>
        <div class="seq-actions">
          <button class="btn sm" onclick={saveSnapshot} disabled={data.readOnly || busy || !snapshot?.selected_key || !dirty}>Enregistrer</button>
          <button class="btn sm" onclick={() => void resetSelected()} disabled={data.readOnly || busy || !selectedKey}>Réinitialiser la scène</button>
          <button class="btn sm" onclick={() => void runAction('motion.sequence.export_config')} disabled={data.readOnly || busy || !selectedKey}>Exporter la configuration</button>
          <button class="btn sm" onclick={() => void runAction('motion.sequence.prepare_preflight')} disabled={data.readOnly || busy || !selectedKey}>Préparer le rendu</button>
        </div>
      </div>

      {#if !snapshot?.selected_key}
        <div class="seq-placeholder">
          <div class="panel-eyebrow">AUCUNE SÉQUENCE SÉLECTIONNÉE</div>
          <h2>Choisissez une séquence Motion</h2>
          <p>Le catalogue contient {sequences.length} séquences réparties en {families.length} familles. La sélection crée la scène puis l’enregistre dans le brouillon du projet.</p>
        </div>
      {:else if selectedDraft && selectedSequence}
        <div class="seq-preview-wrap">
          <div class="seq-preview" class:transparent={selectedDraft.background_mode === 'transparent'} style={`aspect-ratio:${aspect};background:${selectedDraft.background_mode === 'transparent' ? 'transparent' : selectedDraft.background_color}`}>
            <div class="seq-preview-inner" style={`--accent:${selectedDraft.accent_color};--secondary:${selectedDraft.secondary_color}`}>
              {#if valueOf(selectedDraft, 'eyebrow')}
                <span class="seq-eyebrow">{valueOf(selectedDraft, 'eyebrow')}</span>
              {/if}
              <span class="seq-headline">{valueOf(selectedDraft, 'headline')}</span>
              {#if valueOf(selectedDraft, 'support')}
                <span class="seq-support">{valueOf(selectedDraft, 'support')}</span>
              {/if}
              {#if valueOf(selectedDraft, 'value')}
                <span class="seq-value">{valueOf(selectedDraft, 'value')} <em>{valueOf(selectedDraft, 'label')}</em></span>
              {/if}
              {#if valueOf(selectedDraft, 'items')}
                <ul class="seq-items">
                  {#each valueOf(selectedDraft, 'items').split('\n').filter((line) => line.trim().length > 0) as line (line)}
                    <li>{line}</li>
                  {/each}
                </ul>
              {/if}
              {#if valueOf(selectedDraft, 'cta')}
                <span class="seq-cta">{valueOf(selectedDraft, 'cta')} · {valueOf(selectedDraft, 'handle')}</span>
              {/if}
            </div>
          </div>
          <div class="seq-preview-meta">
            <span>{selectedSequence.title} · {selectedSequence.family}</span>
            <span>Style {selectedDraft.style_variant}/6 · mouvement {selectedDraft.animation_mode} · intensité {selectedDraft.intensity}%</span>
            <span>Format {snapshot.format}{selectedDraft.transparent ? ' · fond transparent' : ''}</span>
          </div>
        </div>

        <div class="seq-grid">
          <section class="seq-card">
            <h3>Contenu</h3>
            {#each fieldsFor(selectedSequence.key) as field (field.key)}
              <label class="seq-field">
                <span>{field.label}</span>
                {#if field.multiline}
                  <textarea rows="4" value={valueOf(selectedDraft, field.key)} oninput={(event) => setValue(selectedDraft, field.key, event.currentTarget.value)}></textarea>
                {:else}
                  <input type="text" value={valueOf(selectedDraft, field.key)} oninput={(event) => setValue(selectedDraft, field.key, event.currentTarget.value)} />
                {/if}
              </label>
            {/each}
            <div class="seq-assets">
              {#if selectedDraft.video}<span>Vidéo · {selectedDraft.video.name}</span>{/if}
              {#if selectedDraft.image}<span>Image · {selectedDraft.image.name}</span>{/if}
              {#if selectedDraft.audio}<span>Audio · {selectedDraft.audio.name}</span>{/if}
              {#if !selectedDraft.video && !selectedDraft.image && !selectedDraft.audio}
                <span class="muted">Aucun média associé à cette scène.</span>
              {/if}
            </div>
          </section>

          <section class="seq-card">
            <h3>Style et timing</h3>
            <label class="seq-field">
              <span>Durée · {selectedDraft.duration.toFixed(1)} s</span>
              <input type="range" min="1" max="8" step="0.1" value={selectedDraft.duration} oninput={(event) => { selectedDraft.duration = Number(event.currentTarget.value); touch(); }} />
            </label>
            <div class="seq-field">
              <span>Variante</span>
              <div class="seq-chips" role="group" aria-label="Variante de style">
                {#each [1, 2, 3, 4, 5, 6] as variant (variant)}
                  <button class:active={selectedDraft.style_variant === variant} onclick={() => { selectedDraft.style_variant = variant; touch(); }}>{variant}</button>
                {/each}
              </div>
            </div>
            <label class="seq-field">
              <span>Palette</span>
              <select value={String(selectedDraft.palette_index)} onchange={(event) => applyPalette(selectedDraft, Number(event.currentTarget.value))}>
                {#each data.sequenceCatalog?.palettes ?? [] as palette, index (palette.name)}
                  <option value={String(index)}>{palette.name}</option>
                {/each}
              </select>
            </label>
            <label class="seq-field">
              <span>Police</span>
              <select value={selectedDraft.font} onchange={(event) => { selectedDraft.font = event.currentTarget.value; touch(); }}>
                {#each data.sequenceCatalog?.fonts ?? [] as font (font)}
                  <option value={font}>{font}</option>
                {/each}
              </select>
            </label>
            <label class="seq-field">
              <span>Mode de fond</span>
              <select value={selectedDraft.background_mode} onchange={(event) => { selectedDraft.background_mode = event.currentTarget.value; selectedDraft.transparent = event.currentTarget.value === 'transparent'; touch(); }}>
                {#each data.sequenceCatalog?.background_modes ?? [] as mode (mode)}
                  <option value={mode}>{mode}</option>
                {/each}
              </select>
            </label>
            <label class="seq-field">
              <span>Mouvement</span>
              <select value={selectedDraft.animation_mode} onchange={(event) => { selectedDraft.animation_mode = event.currentTarget.value; touch(); }}>
                {#each data.sequenceCatalog?.animation_modes ?? [] as mode (mode)}
                  <option value={mode}>{mode}</option>
                {/each}
              </select>
            </label>
            <label class="seq-field">
              <span>Intensité · {selectedDraft.intensity}%</span>
              <input type="range" min="10" max="100" step="1" value={selectedDraft.intensity} oninput={(event) => { selectedDraft.intensity = Number(event.currentTarget.value); touch(); }} />
            </label>
            <div class="seq-colors">
              <label class="seq-color">
                <span>Fond</span>
                <input type="color" value={selectedDraft.background_color} oninput={(event) => { selectedDraft.background_color = event.currentTarget.value; touch(); }} />
              </label>
              <label class="seq-color">
                <span>Accent</span>
                <input type="color" value={selectedDraft.accent_color} oninput={(event) => { selectedDraft.accent_color = event.currentTarget.value; touch(); }} />
              </label>
              <label class="seq-color">
                <span>Secondaire</span>
                <input type="color" value={selectedDraft.secondary_color} oninput={(event) => { selectedDraft.secondary_color = event.currentTarget.value; touch(); }} />
              </label>
            </div>
          </section>
        </div>
      {/if}
    </section>

    <aside class="seq-column seq-montage" aria-label="Montage">
      <header>
        <div class="panel-eyebrow">Montage</div>
        <h2>{snapshot?.montage.length ?? 0} scène{(snapshot?.montage.length ?? 0) === 1 ? '' : 's'}</h2>
      </header>
      <button class="btn sm" onclick={addToMontage} disabled={!selectedKey || (snapshot?.montage.length ?? 0) >= 100 || data.readOnly}>+ Ajouter la séquence</button>
      <ol class="seq-montage-list">
        {#each snapshot?.montage ?? [] as key, index (key + index)}
          <li>
            <button class="seq-montage-open" onclick={() => void selectSequence(key)} disabled={busy || data.readOnly}>
              <span>{String(index + 1).padStart(2, '0')}</span>
              <strong>{sequences.find((item) => item.key === key)?.title ?? key}</strong>
              <small>{(snapshot?.drafts[key]?.duration ?? sequences.find((item) => item.key === key)?.duration ?? 0).toFixed(1)} s</small>
            </button>
            <div class="seq-montage-tools">
              <button onclick={() => moveInMontage(index, -1)} disabled={index === 0} aria-label="Monter la scène">↑</button>
              <button onclick={() => moveInMontage(index, 1)} disabled={index + 1 >= (snapshot?.montage.length ?? 0)} aria-label="Descendre la scène">↓</button>
              <button onclick={() => removeFromMontage(index)} aria-label="Retirer la scène">✕</button>
            </div>
          </li>
        {/each}
        {#if (snapshot?.montage.length ?? 0) === 0}
          <li class="seq-empty">Le montage est vide. Ajoutez la séquence sélectionnée pour composer un enchaînement.</li>
        {/if}
      </ol>
      <footer class="seq-montage-total">Durée totale : {totalDuration.toFixed(1)} s</footer>
      {#if preflightReady}
        <div class="seq-preflight">Précontrôle de rendu disponible.</div>
      {/if}
      {#if lastExportPath}
        <div class="seq-export" title={lastExportPath}>Dernier export : {lastExportPath.split(/[\\/]/).pop()}</div>
      {/if}
    </aside>
  </div>
</div>

<style>
  .sequences-view { max-width:1500px; margin:0 auto; }
  .seq-banner { margin:0 0 10px; padding:10px 14px; border-radius:10px; background:var(--bg-panel); font-size:12px; display:flex; align-items:center; justify-content:space-between; gap:12px; }
  .seq-banner.error { color:var(--status-error,#ffaaa5); }
  .seq-banner.warn { color:var(--status-warning,#ffd08a); }
  .seq-banner.ok { color:var(--status-success,#9ce6b8); }
  .seq-layout { display:grid; grid-template-columns:280px minmax(0,1fr) 260px; gap:14px; align-items:start; }
  .seq-column { min-width:0; padding:14px; border-radius:14px; background:var(--bg-panel); box-shadow:0 14px 36px #0002; }
  .seq-column h2 { margin:2px 0 0; font-size:16px; }
  .seq-search { width:100%; margin:10px 0; padding:8px 10px; border-radius:8px; border:1px solid var(--border-subtle,#ffffff1a); background:var(--bg-elevated); color:inherit; font:inherit; }
  .seq-family { display:flex; flex-direction:column; gap:4px; font-size:11px; color:var(--text-secondary); margin-bottom:10px; }
  select, input[type="text"], textarea { width:100%; padding:7px 9px; border-radius:8px; border:1px solid var(--border-subtle,#ffffff1a); background:var(--bg-elevated); color:inherit; font:inherit; }
  textarea { resize:vertical; }
  .seq-list, .seq-montage-list { list-style:none; margin:0; padding:0; display:flex; flex-direction:column; gap:6px; max-height:60vh; overflow:auto; }
  .seq-list button { width:100%; text-align:left; display:flex; flex-direction:column; gap:2px; padding:9px 10px; border-radius:10px; border:1px solid transparent; background:var(--bg-elevated); color:inherit; font:inherit; cursor:pointer; }
  .seq-list button.active { border-color:var(--accent,#7cc7ff); background:color-mix(in srgb,var(--accent,#7cc7ff) 14%,var(--bg-elevated)); }
  .seq-list button span, .seq-list button small { color:var(--text-secondary); font-size:11px; }
  .seq-empty { padding:10px; font-size:12px; color:var(--text-secondary); }
  .seq-editor { display:flex; flex-direction:column; gap:14px; }
  .seq-toolbar { display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:10px; }
  .seq-formats { display:flex; gap:4px; padding:4px; border-radius:10px; background:var(--bg-elevated); }
  .seq-formats button { border:0; border-radius:7px; padding:6px 10px; background:transparent; color:var(--text-secondary); font:inherit; cursor:pointer; }
  .seq-formats button.active { background:var(--bg-panel); color:var(--text-primary); }
  .seq-actions { display:flex; flex-wrap:wrap; gap:6px; }
  .btn { border:1px solid var(--border-subtle,#ffffff1a); background:var(--bg-elevated); color:inherit; border-radius:8px; cursor:pointer; font:inherit; }
  .btn.sm { padding:6px 10px; font-size:12px; }
  .btn:disabled { opacity:.5; cursor:default; }
  .seq-placeholder { padding:28px; border-radius:12px; background:var(--bg-elevated); }
  .seq-placeholder h2 { margin:8px 0; }
  .seq-placeholder p { margin:0; max-width:520px; color:var(--text-secondary); line-height:1.55; }
  .seq-preview-wrap { display:flex; flex-direction:column; gap:8px; }
  .seq-preview { width:100%; max-height:44vh; border-radius:12px; overflow:hidden; display:flex; align-items:center; justify-content:center; }
  .seq-preview.transparent { background-image:linear-gradient(45deg,#2a2a2a 25%,transparent 25%),linear-gradient(-45deg,#2a2a2a 25%,transparent 25%),linear-gradient(45deg,transparent 75%,#2a2a2a 75%),linear-gradient(-45deg,transparent 75%,#2a2a2a 75%); background-size:18px 18px; background-position:0 0,0 9px,9px -9px,-9px 0; }
  .seq-preview-inner { display:flex; flex-direction:column; gap:6px; align-items:center; text-align:center; padding:6%; color:#fff; }
  .seq-eyebrow { font-size:11px; letter-spacing:.22em; text-transform:uppercase; color:var(--accent); }
  .seq-headline { font-size:clamp(18px,3vw,34px); font-weight:800; line-height:1.1; }
  .seq-support { font-size:clamp(11px,1.2vw,15px); color:color-mix(in srgb,#fff 78%,transparent); }
  .seq-value { font-size:clamp(18px,2.6vw,30px); font-weight:700; color:var(--accent); }
  .seq-value em { font-style:normal; font-size:12px; color:var(--secondary); }
  .seq-items { list-style:none; margin:0; padding:0; display:flex; flex-wrap:wrap; gap:4px 10px; justify-content:center; font-size:12px; }
  .seq-items li { padding:2px 8px; border-radius:999px; background:#ffffff1f; }
  .seq-cta { font-size:11px; padding:4px 10px; border-radius:999px; background:var(--accent); color:#111; }
  .seq-preview-meta { display:flex; flex-wrap:wrap; gap:6px 14px; font-size:11px; color:var(--text-secondary); }
  .seq-grid { display:grid; grid-template-columns:repeat(auto-fit,minmax(260px,1fr)); gap:14px; }
  .seq-card { padding:14px; border-radius:12px; background:var(--bg-elevated); display:flex; flex-direction:column; gap:10px; }
  .seq-card h3 { margin:0; font-size:13px; text-transform:uppercase; letter-spacing:.1em; color:var(--text-secondary); }
  .seq-field { display:flex; flex-direction:column; gap:4px; font-size:11px; color:var(--text-secondary); }
  .seq-chips { display:flex; gap:4px; }
  .seq-chips button { flex:1; padding:5px 0; border-radius:7px; border:1px solid var(--border-subtle,#ffffff1a); background:transparent; color:inherit; font:inherit; cursor:pointer; }
  .seq-chips button.active { background:var(--accent,#7cc7ff); color:#111; border-color:transparent; }
  .seq-colors { display:flex; gap:10px; }
  .seq-color { display:flex; flex-direction:column; gap:4px; font-size:11px; color:var(--text-secondary); }
  .seq-color input { width:44px; height:26px; padding:0; border:0; background:transparent; }
  .seq-assets { display:flex; flex-direction:column; gap:3px; font-size:11px; color:var(--text-secondary); }
  .seq-montage { display:flex; flex-direction:column; gap:10px; }
  .seq-montage-list > li { display:flex; align-items:center; gap:6px; }
  .seq-montage-open { flex:1; min-width:0; display:grid; grid-template-columns:auto 1fr auto; gap:6px; align-items:center; padding:8px 9px; border-radius:9px; border:1px solid transparent; background:var(--bg-elevated); color:inherit; font:inherit; text-align:left; cursor:pointer; }
  .seq-montage-open span, .seq-montage-open small { color:var(--text-secondary); font-size:11px; }
  .seq-montage-open strong { font-size:12px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .seq-montage-tools { display:flex; gap:2px; }
  .seq-montage-tools button { width:22px; height:24px; border-radius:6px; border:1px solid var(--border-subtle,#ffffff1a); background:transparent; color:inherit; cursor:pointer; font-size:11px; }
  .seq-montage-tools button:disabled { opacity:.35; cursor:default; }
  .seq-montage-total { font-size:12px; color:var(--text-secondary); }
  .seq-preflight, .seq-export { font-size:11px; padding:7px 9px; border-radius:8px; background:var(--bg-elevated); color:var(--text-secondary); overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
  .muted { color:var(--text-secondary); }
  input[type="range"] { width:100%; accent-color:var(--accent,#7cc7ff); }
  @media(max-width:1180px) { .seq-layout { grid-template-columns:1fr; } .seq-list, .seq-montage-list { max-height:320px; } }
</style>
