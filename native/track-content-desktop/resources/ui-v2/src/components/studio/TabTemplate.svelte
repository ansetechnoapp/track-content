<script lang="ts">
  import { bridge } from '../../lib/ipc';
  import { app } from '../../lib/state.svelte';
  import { studio } from '../../lib/studio.svelte';
  import type { WebStyleItem } from '../../lib/types';

  type CategoryFilter = 'all' | 'motion' | 'titles' | 'quiz';

  let categoryFilter = $state<CategoryFilter>('all');
  let customTemplateName = $state('');
  let webVideoUrl = $state('');

  const templates = $derived(studio.data?.templates?.items ?? []);
  const bricks = $derived(studio.data?.templateBricks ?? []);
  const webStyles = $derived.by<WebStyleItem[]>(() => {
    const raw = studio.data?.webStyles;
    if (Array.isArray(raw)) return raw;
    if (raw && typeof raw === 'object' && Array.isArray((raw as { templates?: unknown[] }).templates)) {
      return (raw as { templates: WebStyleItem[] }).templates;
    }
    return [];
  });

  const selectedTextCount = $derived.by(() => {
    const comp = studio.activeComp;
    if (!comp) return 0;
    const ids = new Set(studio.selectedClipIds);
    if (studio.selectedClipId) ids.add(studio.selectedClipId);
    return comp.text_clips.filter((c) => ids.has(c.clip_id)).length;
  });

  const nonTextSelected = $derived.by(() => {
    const ids = new Set(studio.selectedClipIds);
    if (studio.selectedClipId) ids.add(studio.selectedClipId);
    return ids.size > selectedTextCount;
  });

  function isTitleCat(cat: string): boolean {
    const c = (cat || '').toLowerCase();
    return c.includes('title') || c.includes('titre');
  }
  function isQuizCat(cat: string): boolean {
    return (cat || '').toLowerCase() === 'quiz';
  }
  function matchesCategory(cat: string, filter: CategoryFilter): boolean {
    if (filter === 'all') return true;
    if (filter === 'quiz') return isQuizCat(cat);
    if (filter === 'titles') return isTitleCat(cat);
    return !isQuizCat(cat) && !isTitleCat(cat);
  }

  const queryMatchedTemplates = $derived.by(() => {
    const q = studio.templateQuery.trim().toLowerCase();
    if (!q) return templates;
    return templates.filter((t) =>
      `${t.name} ${t.category} ${t.description ?? ''}`.toLowerCase().includes(q),
    );
  });

  const sceneCategoryCounts = $derived.by(() => ({
    all: queryMatchedTemplates.length,
    motion: queryMatchedTemplates.filter((t) => matchesCategory(t.category, 'motion')).length,
    titles: queryMatchedTemplates.filter((t) => matchesCategory(t.category, 'titles')).length,
    quiz: queryMatchedTemplates.filter((t) => matchesCategory(t.category, 'quiz')).length,
  }));

  const filteredTemplates = $derived.by(() => {
    const list = queryMatchedTemplates.filter((t) => matchesCategory(t.category, categoryFilter));
    if (list.length === 0 && studio.templateQuery.trim() && queryMatchedTemplates.length > 0) {
      return queryMatchedTemplates;
    }
    return list;
  });

  const brickCategoryCounts = $derived.by(() => {
    const seen = new Map<string, string>();
    for (const b of bricks) seen.set(b.templateId, b.category);
    const cats = [...seen.values()];
    return {
      all: cats.length,
      motion: cats.filter((c) => matchesCategory(c, 'motion')).length,
      titles: cats.filter((c) => matchesCategory(c, 'titles')).length,
      quiz: cats.filter((c) => matchesCategory(c, 'quiz')).length,
    };
  });

  const filteredBricks = $derived.by(() => {
    const q = studio.templateQuery.trim().toLowerCase();
    return bricks.filter((b) => {
      if (!matchesCategory(b.category, categoryFilter)) return false;
      if (!q) return true;
      return `${b.templateName} ${b.trackName} ${b.category} ${brickLabel(b.templateId, b.trackName)}`
        .toLowerCase()
        .includes(q);
    });
  });

  const BRICK_LABELS: Record<string, string> = {
    'Carte indice': 'Bandeau indice',
    'Question': 'Bloc question',
    'Choix A / B / C': 'Cartes choix A / B / C',
    'Chrono': 'Barre chrono',
    'Titre': 'Titre animé',
    'Sous-titre': 'Sous-titre éditorial',
    'Fond': 'Fond opaque',
    'Badge': 'Badge catégorie',
    'Repère': 'Repère numéroté (nombre + titre)',
    'Citation': 'Bloc citation',
    'Auteur': 'Ligne auteur',
    'Chiffre clé': 'Compteur chiffre clé',
    'Légende': 'Légende explicative',
    'Barre': 'Barre de progression',
    'Indicateur': 'Indicateur de section',
    'Conclusion': 'Carton de conclusion',
    'Appel à l’action': 'Bandeau appel à l’action',
    'Logo': 'Emplacement logo',
    'Séparateur': 'Filet séparateur',
    'Tableau': 'Grille de données',
    'Étiquette': 'Étiquette contextuelle',
    'Chronologie': 'Frise chronologique',
    'Comparatif': 'Bloc comparatif',
    'Liste': 'Liste à puces',
    'Alerte': 'Encadré alerte',
    'Astuce': 'Encadré astuce',
    'Source': 'Mention source',
    'Chapitre': 'Carton chapitre',
    'Intro': 'Carton d’introduction',
    'Outro': 'Carton de fin',
  };

  function brickLabel(templateId: string, trackName: string): string {
    if (BRICK_LABELS[trackName]) return BRICK_LABELS[trackName];
    if (templateId.includes('quiz') && trackName.toLowerCase().includes('score')) return 'Compteur score';
    if (trackName.startsWith('T_')) return `Texte · ${trackName.slice(2)}`;
    if (trackName.startsWith('G_')) return `Graphique · ${trackName.slice(2)}`;
    if (trackName.startsWith('I_')) return `Image · ${trackName.slice(2)}`;
    if (trackName.startsWith('V_')) return `Vidéo · ${trackName.slice(2)}`;
    if (trackName.startsWith('A_')) return `Audio · ${trackName.slice(2)}`;
    return trackName;
  }

  function formatDuration(sec?: number): string {
    if (!sec) return '6';
    return Number.isInteger(sec) ? String(sec) : sec.toFixed(1);
  }

  function startDragScene(event: DragEvent, templateId: string): void {
    if (!studio.activeComp || !event.dataTransfer) return;
    event.dataTransfer.effectAllowed = 'copy';
    event.dataTransfer.setData(
      'application/x-tc-template',
      JSON.stringify({ templateId, transparentBackground: studio.templateTransparentBg }),
    );
  }

  function startDragBrick(event: DragEvent, templateId: string, trackName: string): void {
    if (!studio.activeComp || !event.dataTransfer) return;
    event.dataTransfer.effectAllowed = 'copy';
    event.dataTransfer.setData(
      'application/x-tc-brick',
      JSON.stringify({ templateId, trackName }),
    );
  }

  async function copyExtractorCommand(): Promise<void> {
    const url = webVideoUrl.trim();
    if (!url) return;
    const cmd = `node tools/motion-style-extractor.mjs "${url}"`;
    await navigator.clipboard?.writeText(cmd).catch(() => undefined);
    app.notify('success', 'Commande extracteur copiée dans le presse-papier.');
  }
</script>

<div class="tpl-wrap">
  <div class="tpl-header">
    <div class="tpl-eyebrow">TEMPLATES · MOTION, TITRES & QUIZ</div>
    <div class="tpl-subtitle">
      Glisse un gabarit complet sur la timeline ou compose à la carte avec des briques.
    </div>
  </div>

  <div class="seg-group" style="width:100%;">
    <button
      class="seg-btn"
      style="flex:1;"
      class:active={studio.templateSubTab === 'montages'}
      onclick={() => (studio.templateSubTab = 'montages')}
    >
      Montages et scènes
    </button>
    <button
      class="seg-btn"
      style="flex:1;"
      class:active={studio.templateSubTab === 'briques'}
      onclick={() => (studio.templateSubTab = 'briques')}
    >
      Briques
    </button>
    <button
      class="seg-btn"
      style="flex:1;"
      class:active={studio.templateSubTab === 'web_styles'}
      onclick={() => (studio.templateSubTab = 'web_styles')}
    >
      Styles web
    </button>
  </div>

  {#if studio.templateSubTab === 'montages'}
    <div class="tpl-subtitle">
      Chaque carte insère ses briques sur leurs propres pistes. Clique pour insérer à la tête de lecture, ou glisse sur la timeline.
    </div>

    <input
      class="text-input"
      style="height:26px;"
      placeholder="Rechercher un gabarit motion, un titre ou un quiz…"
      bind:value={studio.templateQuery}
    />

    <div class="tpl-filter-bar">
      <div class="tpl-cat-pills">
        {#each [
          ['all', 'Tous', sceneCategoryCounts.all],
          ['motion', 'Motion', sceneCategoryCounts.motion],
          ['titles', 'Titres', sceneCategoryCounts.titles],
          ['quiz', 'Quiz', sceneCategoryCounts.quiz],
        ] as [key, label, count]}
          {#if key === 'all' || Number(count) > 0}
            <button
              class="tpl-pill"
              class:active={categoryFilter === key}
              onclick={() => (categoryFilter = key as CategoryFilter)}
            >
              {label} ({count})
            </button>
          {/if}
        {/each}
      </div>

      <button
        class="tpl-overlay-toggle"
        class:active={studio.templateTransparentBg}
        onclick={() => (studio.templateTransparentBg = !studio.templateTransparentBg)}
        title="Active ou désactive la piste de fond du gabarit pour le superposer sur un rush."
      >
        {studio.templateTransparentBg ? 'Overlay transparent' : 'Avec décor complet'}
      </button>
    </div>

    {#if filteredTemplates.length === 0}
      <div class="empty-box">Aucun gabarit ne correspond à ce filtre.</div>
    {:else}
      <div class="tpl-scene-grid">
        {#each filteredTemplates as tpl (tpl.id)}
          {@const formats = (tpl.supported_aspect_ratios ?? ['16:9']).join(' · ')}
          {@const dur = formatDuration(tpl.duration_seconds_default)}
          <button
            type="button"
            class="tpl-scene-card"
            draggable={Boolean(studio.activeComp)}
            ondragstart={(e) => startDragScene(e, tpl.id)}
            onclick={() => void studio.applyTemplate(tpl.id)}
            title={`${tpl.name} (${dur} s · ${formats}) — ${tpl.description ?? ''} — Clique pour insérer à la tête de lecture ou glisse sur la timeline.`}
          >
            <div class="tpl-thumb">
              <svg viewBox="0 0 120 78" class="tpl-thumb-svg" aria-hidden="true">
                <rect x="0" y="0" width="120" height="78" rx="4" fill="#131924" />
                {#if tpl.id.includes('scanner')}
                  <rect x="16" y="10" width="88" height="58" rx="4" fill="#192334" stroke="#22b8cf" stroke-width="1.4" />
                  <rect x="23" y="21" width="74" height="8" rx="2" fill="#14263a" />
                  <rect x="23" y="34" width="74" height="8" rx="2" fill="#14263a" />
                  <rect x="23" y="47" width="74" height="8" rx="2" fill="#14263a" />
                  <line x1="22" y1="62" x2="78" y2="62" stroke="#f59e0b" stroke-width="2.5" />
                {:else if tpl.id.includes('mosaic')}
                  <rect x="10" y="10" width="46" height="26" rx="3" fill="#22b8cf" fill-opacity="0.28" stroke="#22b8cf" stroke-width="1" />
                  <rect x="64" y="10" width="46" height="26" rx="3" fill="#6366f1" fill-opacity="0.32" />
                  <rect x="10" y="42" width="46" height="26" rx="3" fill="#f59e0b" fill-opacity="0.3" />
                  <rect x="64" y="42" width="46" height="26" rx="3" fill="#10b981" fill-opacity="0.28" />
                {:else if tpl.category === 'quiz'}
                  <rect x="12" y="14" width="96" height="16" rx="4" fill="#22b8cf" fill-opacity="0.25" />
                  <rect x="12" y="36" width="45" height="14" rx="3" fill="#1e293b" stroke="#38bdf8" stroke-width="1" />
                  <rect x="63" y="36" width="45" height="14" rx="3" fill="#1e293b" />
                  <rect x="12" y="55" width="96" height="10" rx="3" fill="#f59e0b" fill-opacity="0.5" />
                {:else if isTitleCat(tpl.category)}
                  <rect x="18" y="24" width="84" height="12" rx="3" fill="#e2e8f0" fill-opacity="0.9" />
                  <rect x="30" y="43" width="60" height="8" rx="2" fill="#22b8cf" fill-opacity="0.7" />
                {:else}
                  <rect x="14" y="18" width="52" height="42" rx="4" fill="#1d3247" />
                  <rect x="72" y="18" width="34" height="18" rx="3" fill="#22b8cf" fill-opacity="0.45" />
                  <rect x="72" y="42" width="34" height="18" rx="3" fill="#64748b" fill-opacity="0.4" />
                {/if}
              </svg>

              <span class="tpl-thumb-badge" class:quiz={tpl.category === 'quiz'}>
                {formats} · {dur} s
              </span>
              <span class="tpl-plus-fab" aria-hidden="true">+</span>
            </div>

            <div class="tpl-scene-name">{tpl.name}</div>
          </button>
        {/each}
      </div>
    {/if}

  {:else if studio.templateSubTab === 'briques'}
    <div class="tpl-subtitle">
      Une brique = une piste sémantique du gabarit, posée seule et sans fond.
    </div>

    <input
      class="text-input"
      style="height:26px;"
      placeholder="Rechercher une brique (motion, titre, quiz…)"
      bind:value={studio.templateQuery}
    />

    <div class="tpl-cat-pills">
      {#each [
        ['all', 'Tous', brickCategoryCounts.all],
        ['motion', 'Motion', brickCategoryCounts.motion],
        ['titles', 'Titres', brickCategoryCounts.titles],
        ['quiz', 'Quiz', brickCategoryCounts.quiz],
      ] as [key, label, count]}
        {#if key === 'all' || Number(count) > 0}
          <button
            class="tpl-pill"
            class:active={categoryFilter === key}
            onclick={() => (categoryFilter = key as CategoryFilter)}
          >
            {label} ({count})
          </button>
        {/if}
      {/each}
    </div>

    {#if filteredBricks.length === 0}
      <div class="empty-box">Aucune brique disponible.</div>
    {:else}
      <div class="tpl-brick-list">
        {#each filteredBricks as brick (`${brick.templateId}-${brick.trackName}`)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="tpl-brick-row"
            draggable={Boolean(studio.activeComp)}
            ondragstart={(e) => startDragBrick(e, brick.templateId, brick.trackName)}
            title="Glisse sur la piste de ton choix : la brique arrive sans fond."
          >
            <div class="tpl-brick-thumb">
              <svg viewBox="0 0 52 30" width="52" height="30" aria-hidden="true">
                <rect x="0" y="0" width="52" height="30" rx="4" fill="#131924" />
                <rect x="6" y="7" width="40" height="6" rx="2" fill={brick.category === 'quiz' ? '#22b8cf' : '#94a3b8'} fill-opacity="0.85" />
                <rect x="6" y="17" width="26" height="5" rx="2" fill="#475569" />
              </svg>
            </div>
            <div class="tpl-brick-meta">
              <div class="tpl-brick-title">{brickLabel(brick.templateId, brick.trackName)}</div>
              <div class="tpl-brick-sub">
                {brick.templateName} · {brick.clipCount} calque{brick.clipCount > 1 ? 's' : ''}
              </div>
            </div>
            <button
              class="tpl-overlay-btn"
              disabled={!studio.activeComp}
              title="Pose cette brique seule, sans fond, à la tête de lecture"
              onclick={() => void studio.applyTemplateBrick(brick.templateId, brick.trackName)}
            >
              + Superposer
            </button>
          </div>
        {/each}
      </div>
    {/if}

  {:else}
    <div class="tpl-web-card">
      <div class="tpl-web-head">ENREGISTRER LA SÉLECTION</div>
      <div class="tpl-subtitle">
        {selectedTextCount} calque{selectedTextCount > 1 ? 's' : ''} texte sélectionné{selectedTextCount > 1 ? 's' : ''}. Le gabarit est écrit dans tes templates personnels.
      </div>
      <input
        class="text-input"
        style="height:26px;"
        placeholder="Nom du gabarit"
        bind:value={customTemplateName}
      />
      <button
        class="btn sm"
        disabled={!studio.activeComp || nonTextSelected || selectedTextCount < 2 || !customTemplateName.trim()}
        title={nonTextSelected
          ? 'Un gabarit ne contient que des calques texte : retire les médias de la sélection.'
          : selectedTextCount < 2
            ? 'Sélectionne au moins deux calques texte puis nomme le gabarit.'
            : 'Crée un gabarit motion réutilisable'}
        onclick={() => {
          const name = customTemplateName.trim();
          if (!name) return;
          void bridge
            .call('studio.template.save_custom', {
              name,
              clipIds: studio.selectedClipIds,
            })
            .then(() => {
              customTemplateName = '';
              app.notify('info', `Gabarit « ${name} » enregistré.`);
              void studio.bootstrap();
            })
            .catch((err: unknown) => app.notify('error', String(err)));
        }}
      >
        Enregistrer comme template
      </button>
    </div>

    <div class="tpl-web-card">
      <div class="tpl-web-head">EXTRACTEUR DE STYLE WEB</div>
      <div class="tpl-subtitle">
        Analyse une vidéo de référence (30 s max) et produit un blueprint JSON réutilisable.
      </div>
      <input
        class="text-input"
        style="height:26px;"
        placeholder="URL ou chemin .mp4"
        bind:value={webVideoUrl}
      />
      <button
        class="btn sm"
        disabled={!webVideoUrl.trim()}
        title={webVideoUrl.trim()
          ? 'Copie la commande node tools/motion-style-extractor.mjs à confier à l’agent.'
          : 'Colle d’abord l’adresse de la vidéo de référence.'}
        onclick={() => void copyExtractorCommand()}
      >
        Copier commande extracteur
      </button>
    </div>

    {#if webStyles.length > 0}
      <div class="tpl-eyebrow" style="margin-top:4px;">STYLES TEXTE-MOTION CHARGÉS ({webStyles.length})</div>
      {#each webStyles as style, idx (style.id ?? idx)}
        <div class="studio-card">
          <div class="studio-card-head">
            <span class="studio-card-title">{style.name || style.label || style.id || `Style ${idx + 1}`}</span>
            {#if style.category}<span class="badge">{style.category}</span>{/if}
          </div>
          {#if style.description}
            <div class="studio-card-desc">{style.description}</div>
          {/if}
        </div>
      {/each}
    {/if}
  {/if}
</div>

<style>
  .tpl-wrap { display: flex; flex-direction: column; gap: 7px; }
  .tpl-header { display: flex; flex-direction: column; gap: 2px; }
  .tpl-eyebrow {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .tpl-subtitle { font-size: 10.5px; color: var(--text-muted); line-height: 1.35; }
  .tpl-filter-bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 5px; }
  .tpl-cat-pills { display: flex; flex-wrap: wrap; gap: 4px; }
  .tpl-pill {
    border: none;
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 10.5px;
    font-weight: 500;
    padding: 3px 7px;
    border-radius: 5px;
    cursor: pointer;
  }
  .tpl-pill:hover { background: var(--bg-surface-hover); color: var(--text-primary); }
  .tpl-pill.active { background: var(--accent-soft); color: var(--accent); font-weight: 700; }
  .tpl-overlay-toggle {
    border: none;
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: 10.5px;
    padding: 3px 8px;
    border-radius: 5px;
    cursor: pointer;
  }
  .tpl-overlay-toggle.active { background: var(--accent-soft); color: var(--accent); font-weight: 600; }
  .tpl-scene-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(96px, 1fr)); gap: 8px; }
  .tpl-scene-card {
    border: none;
    background: var(--bg-surface);
    border-radius: 7px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 5px;
    cursor: grab;
    text-align: left;
    color: var(--text-primary);
    transition: background 110ms ease, box-shadow 110ms ease, transform 110ms var(--ease-smooth);
  }
  .tpl-scene-card:hover {
    background: var(--bg-surface-hover);
    box-shadow: inset 0 0 0 1.5px var(--accent);
    transform: translateY(-1px);
  }
  .tpl-thumb { position: relative; width: 100%; aspect-ratio: 16 / 10.4; border-radius: 4px; overflow: hidden; }
  .tpl-thumb-svg { display: block; width: 100%; height: 100%; }
  .tpl-thumb-badge {
    position: absolute;
    top: 4px;
    left: 4px;
    padding: 1px 5px;
    border-radius: 3px;
    font-size: 8.5px;
    font-weight: 600;
    background: rgba(0, 0, 0, 0.7);
    color: var(--text-muted);
    max-width: calc(100% - 8px);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tpl-thumb-badge.quiz { color: var(--accent); }
  .tpl-plus-fab {
    position: absolute;
    right: 4px;
    bottom: 4px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: rgba(10, 12, 18, 0.78);
    border: 1px solid rgba(255, 255, 255, 0.22);
    color: #f1f5f9;
    font-size: 12px;
    font-weight: 700;
    line-height: 16px;
    text-align: center;
  }
  .tpl-scene-card:hover .tpl-plus-fab { background: var(--accent); color: var(--accent-fg); border-color: transparent; }
  .tpl-scene-name { font-size: 11px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tpl-scene-card:hover .tpl-scene-name { color: var(--accent); }
  .tpl-brick-list { display: flex; flex-direction: column; gap: 5px; }
  .tpl-brick-row {
    background: var(--bg-surface);
    border-radius: 7px;
    padding: 6px;
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: grab;
  }
  .tpl-brick-row:hover { background: var(--bg-surface-hover); }
  .tpl-brick-thumb { width: 52px; height: 30px; flex-shrink: 0; border-radius: 4px; overflow: hidden; }
  .tpl-brick-meta { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .tpl-brick-title { font-size: 11.5px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tpl-brick-sub { font-size: 10px; color: var(--text-muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tpl-overlay-btn {
    border: none;
    background: transparent;
    color: var(--accent);
    font-size: 10.5px;
    font-weight: 600;
    padding: 3px 5px;
    border-radius: 4px;
    cursor: pointer;
    flex-shrink: 0;
  }
  .tpl-overlay-btn:hover:not(:disabled) { background: var(--accent-soft); }
  .tpl-overlay-btn:disabled { opacity: 0.4; cursor: default; }
  .tpl-web-card { background: var(--bg-surface); border-radius: 8px; padding: 10px; display: flex; flex-direction: column; gap: 6px; }
  .tpl-web-head { font-size: 10.5px; font-weight: 700; letter-spacing: 0.04em; color: var(--accent); }
</style>
