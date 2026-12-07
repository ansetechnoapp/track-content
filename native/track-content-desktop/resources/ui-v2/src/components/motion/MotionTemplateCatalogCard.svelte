<script lang="ts">
  import {
    asRecord,
    numberAt,
    stringAt,
    stringsAt,
  } from './motionTemplateHelpers';

  let {
    templates,
    categories,
    visibleTemplates,
    activeTemplate,
    activeTemplateId,
    classicCount,
    pipelineCount,
    disabled,
    pickerDisabled,
    search = $bindable(''),
    categoryId = $bindable(''),
    collection = $bindable<'motion' | 'specialized' | 'all'>('motion'),
    onImportMedia,
    onChooseTemplate,
  }: {
    templates: unknown[];
    categories: unknown[];
    visibleTemplates: unknown[];
    activeTemplate: unknown;
    activeTemplateId: string;
    classicCount: number;
    pipelineCount: number;
    disabled: boolean;
    pickerDisabled: boolean;
    search: string;
    categoryId: string;
    collection: 'motion' | 'specialized' | 'all';
    onImportMedia: (kind: 'image' | 'video' | 'audio') => void;
    onChooseTemplate: (templateId: string) => void;
  } = $props();
</script>

<section class="catalog-card">
  <div class="catalog-controls">
    <label class="search-field">
      <span>Rechercher</span>
      <input bind:value={search} placeholder="nom, catégorie, usage, tags…" />
    </label>
    <label class="category-field">
      <span>Catégorie</span>
      <select bind:value={categoryId}>
        <option value="">Toutes les catégories</option>
        {#each categories as category}
          <option value={stringAt(category, 'id', '')}>{stringAt(category, 'name', 'Catégorie')}</option>
        {/each}
      </select>
    </label>
    <div class="import-actions" aria-label="Importer des médias">
      <button class="btn sm" {disabled} onclick={() => onImportMedia('image')}>Importer plusieurs images…</button>
      <button class="btn sm" {disabled} onclick={() => onImportMedia('video')}>Vidéo de fond…</button>
      <button class="btn sm" {disabled} onclick={() => onImportMedia('audio')}>Audio / narration…</button>
    </div>
  </div>

  <div class="collection-switch" role="group" aria-label="Collection de templates">
    <button class:active={collection === 'motion'} onclick={() => (collection = 'motion')}>Templates Motion classiques · {classicCount}</button>
    <button class:active={collection === 'specialized'} onclick={() => (collection = 'specialized')}>Chaînes multi-outils · {pipelineCount}</button>
    <button class:active={collection === 'all'} onclick={() => (collection = 'all')}>Tout · {templates.length}</button>
  </div>

  {#if templates.length === 0}
    <div class="empty-note">Catalogue de templates indisponible.</div>
  {:else}
    <div class="picker-row">
      <label class="template-picker">
        <span>Template</span>
        <select
          value={activeTemplateId}
          disabled={pickerDisabled}
          onchange={(event) => onChooseTemplate(event.currentTarget.value)}
        >
          {#if activeTemplate && !visibleTemplates.some((template) => stringAt(template, 'id', '') === activeTemplateId)}
            <option value={activeTemplateId}>{stringAt(activeTemplate, 'name', activeTemplateId)} · sélection actuelle</option>
          {/if}
          {#each visibleTemplates as template}
            <option value={stringAt(template, 'id', '')}>{stringAt(template, 'name', stringAt(template, 'id'))}</option>
          {/each}
        </select>
      </label>
      <span class="result-count">{visibleTemplates.length} template(s) affiché(s)</span>
    </div>
  {/if}

  {#if activeTemplate}
    <div class="template-summary">
      <p>{stringAt(activeTemplate, 'description', '')}</p>
      <div class="template-metadata">
        <span>Mouvement {stringAt(activeTemplate, 'motion')}</span>
        <span>Profil {stringAt(asRecord(activeTemplate).motionProfile, 'label', 'Profil non renseigné')}</span>
        <span>Transition {stringAt(activeTemplate, 'transition')}</span>
        <span>Effet {stringAt(activeTemplate, 'effect')}</span>
        <span>Disposition {stringAt(activeTemplate, 'layout')}</span>
      </div>
      {#if stringsAt(activeTemplate, 'tags').length}
        <div class="tag-list">{#each stringsAt(activeTemplate, 'tags') as tag}<span>{tag}</span>{/each}</div>
      {/if}
    </div>

    {#if asRecord(activeTemplate).automation}
      {@const automation = asRecord(activeTemplate).automation}
      <section class="info-panel automation-panel">
        <div class="info-heading">
          <strong>Automatisation · {stringAt(automation, 'label')} · {stringAt(automation, 'level', 'direct')}</strong>
          <span>Déclencheur : {stringAt(automation, 'trigger')} · série {asRecord(automation).batchable === true ? 'prête' : 'guidée'} · {numberAt(automation, 'estimatedManualActions')} action(s) manuelle(s) estimée(s)</span>
        </div>
        <p>{stringAt(automation, 'shortDescription', '')}</p>
        <div class="info-columns">
          {#each [['inputs', 'Entrées'], ['outputs', 'Sorties automatiques'], ['parameters', 'Paramètres']] as section}
            <div><strong>{section[1]}</strong><ul>{#each stringsAt(automation, section[0]) as item}<li>{item}</li>{/each}</ul></div>
          {/each}
        </div>
      </section>
    {/if}

    {#if asRecord(activeTemplate).pipeline}
      {@const pipeline = asRecord(activeTemplate).pipeline}
      <section class="info-panel pipeline-panel">
        <strong>{stringAt(pipeline, 'label', 'Chaîne multi-outils')}</strong>
        <p>{stringAt(pipeline, 'description', '')}</p>
        {#if Array.isArray(asRecord(pipeline).stages)}
          <ol class="pipeline-stages">
            {#each (asRecord(pipeline).stages as unknown[]) ?? [] as stage, index}
              <li><span>{index + 1}</span><div><strong>{stringAt(stage, 'name', stringAt(stage, 'tool', `Étape ${index + 1}`))}</strong><small>{stringAt(stage, 'description', stringAt(stage, 'output', ''))}</small></div></li>
            {/each}
          </ol>
        {/if}
        <p class="warning-copy">La chaîne décrit les outils et sorties attendus; chaque moteur spécialisé doit être précontrôlé séparément avant exécution.</p>
      </section>
    {/if}
  {/if}
</section>

<style>
  .catalog-card { min-width:0; padding:14px 16px; border-radius:13px; background:var(--bg-panel); box-shadow:0 10px 28px #0002; }
  .catalog-controls { display:grid; grid-template-columns:minmax(220px,1fr) minmax(180px,260px) auto; align-items:end; gap:9px; }
  .search-field,.category-field,.template-picker { display:grid; gap:5px; min-width:0; color:var(--text-secondary); font-size:12px; }
  input,select { min-width:0; border:1px solid color-mix(in srgb,var(--text-secondary) 18%,transparent); border-radius:8px; padding:8px 9px; color:var(--text-primary); background:var(--bg-elevated); font:inherit; }
  .import-actions,.collection-switch { display:flex; flex-wrap:wrap; align-items:center; gap:6px; }
  .btn { border:1px solid color-mix(in srgb,var(--text-secondary) 17%,transparent); border-radius:8px; padding:7px 10px; color:var(--text-primary); background:var(--bg-elevated); cursor:pointer; font:inherit; font-size:12px; }
  .btn:hover:not(:disabled) { border-color:color-mix(in srgb,var(--accent,#7ac8c5) 62%,transparent); }
  .btn:disabled { cursor:not-allowed; opacity:.48; }
  .collection-switch { margin-top:12px; padding:4px; border-radius:10px; background:var(--bg-app); }
  .collection-switch button { border:0; border-radius:7px; padding:7px 10px; color:var(--text-secondary); background:transparent; cursor:pointer; font:inherit; font-size:12px; }
  .collection-switch button.active { color:var(--text-primary); background:var(--bg-elevated); box-shadow:0 3px 12px #0003; }
  .picker-row { display:flex; align-items:end; gap:10px; margin-top:12px; }
  .template-picker { flex:1; }
  .result-count { color:var(--text-secondary); font-size:11px; }
  .template-summary { margin-top:11px; padding-top:10px; border-top:1px solid color-mix(in srgb,var(--text-secondary) 12%,transparent); }
  .template-summary p,.info-panel p { margin:0 0 8px; color:var(--text-secondary); font-size:12px; line-height:1.5; }
  .template-metadata,.tag-list { display:flex; flex-wrap:wrap; gap:5px 12px; color:var(--text-secondary); font-size:11px; }
  .tag-list { margin-top:8px; }
  .tag-list span { padding:3px 7px; border-radius:999px; background:var(--bg-app); }
  .info-panel { margin-top:10px; padding:12px; border-radius:10px; background:var(--bg-app); }
  .info-heading { display:flex; flex-wrap:wrap; justify-content:space-between; gap:5px 12px; font-size:12px; }
  .info-heading span { color:var(--text-secondary); font-size:11px; }
  .info-panel > p { margin-top:7px; }
  .info-columns { display:grid; grid-template-columns:repeat(3,minmax(0,1fr)); gap:10px; margin-top:8px; font-size:11px; }
  .info-columns ul { margin:5px 0 0; padding-left:17px; color:var(--text-secondary); line-height:1.5; }
  .pipeline-stages { display:grid; grid-template-columns:repeat(auto-fit,minmax(150px,1fr)); gap:7px; margin:9px 0; padding:0; list-style:none; }
  .pipeline-stages li { display:flex; align-items:flex-start; gap:8px; padding:8px; border-radius:8px; background:var(--bg-panel); }
  .pipeline-stages li > span { display:grid; width:20px; height:20px; place-items:center; border-radius:50%; background:var(--bg-elevated); font-size:10px; }
  .pipeline-stages li div { display:grid; gap:3px; }
  .pipeline-stages small { color:var(--text-secondary); font-size:10px; line-height:1.4; }
  .warning-copy { color:var(--status-warning,#edc47b)!important; }
  .empty-note { padding:10px; color:var(--text-secondary); font-size:12px; }
  @media(max-width:1050px) { .catalog-controls { grid-template-columns:1fr 1fr; } .import-actions { grid-column:1/-1; } }
  @media(max-width:650px) { .catalog-card { padding:12px; } .catalog-controls { grid-template-columns:1fr; } .import-actions { grid-column:auto; } .picker-row { align-items:stretch; flex-direction:column; } .collection-switch { align-items:stretch; flex-direction:column; } .collection-switch button { text-align:left; } .info-columns { grid-template-columns:1fr; } }
</style>
