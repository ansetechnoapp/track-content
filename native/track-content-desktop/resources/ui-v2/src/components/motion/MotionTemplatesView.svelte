<script lang="ts">
  import type { MotionUiPayload } from '../../lib/motion.svelte';
  import MotionTemplateCatalogCard from './MotionTemplateCatalogCard.svelte';
  import MotionTemplateStoryboardCard from './MotionTemplateStoryboardCard.svelte';
  import {
    asRecord,
    buildAutomationRecipe,
    cloneDraft,
    displayArtifact,
    evaluateLocalPreflight,
    makeMotionSlot,
    reindexSlots,
    stringAt,
    stringsAt,
    type MotionDraft,
    type MotionSlot,
  } from './motionTemplateHelpers';

  type Props = {
    data: MotionUiPayload;
    busy?: boolean;
    error?: string | null;
    onSave(draft: unknown, quality: 'preview' | 'final'): void;
    onAction(method: string, params?: Record<string, unknown>): Promise<unknown>;
    onRefresh(): void;
  };

  let { data, busy = false, error = null, onSave, onAction, onRefresh }: Props = $props();

  let draft = $state<MotionDraft | null>(cloneDraft(data.templateDraft));
  let quality = $state<'preview' | 'final'>('preview');
  let search = $state('');
  let categoryId = $state('');
  let collection = $state<'motion' | 'specialized' | 'all'>('motion');
  let dirty = $state(false);
  let localActionBusy = $state(false);
  let waitingToSave = $state(false);
  let actionError = $state('');
  let actionStatus = $state('');
  let actionResult = $state<unknown>(null);
  let engineStage = $state<'idle' | 'preflight' | 'plan' | 'render'>('idle');
  let saveStatus = $state('');
  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let latestIncomingSignature = JSON.stringify(data.templateDraft ?? null);
  let latestSubmittedSignature = '';

  $effect(() => {
    const incoming = data.templateDraft;
    const signature = JSON.stringify(incoming ?? null);
    if (signature === latestIncomingSignature) return;
    latestIncomingSignature = signature;
    if (signature === latestSubmittedSignature) {
      draft = cloneDraft(incoming);
      dirty = false;
      latestSubmittedSignature = '';
      saveStatus = 'Brouillon Motion enregistré.';
    } else if (!dirty) {
      draft = cloneDraft(incoming);
      saveStatus = '';
    }
  });

  $effect(() => {
    if (!busy && waitingToSave) {
      waitingToSave = false;
      queueSave(0);
    }
  });

  const templates = $derived(data.templateCatalog?.templates ?? []);
  const categories = $derived(data.templateCatalog?.categories ?? []);
  const activeTemplate = $derived(
    templates.find((template) => stringAt(template, 'id', '') === (draft?.templateId ?? '')) ?? null,
  );
  const classicCount = $derived(templates.filter((template) => !asRecord(template).pipeline).length);
  const pipelineCount = $derived(templates.length - classicCount);
  const visibleTemplates = $derived.by(() => {
    const query = search.trim().toLocaleLowerCase();
    return templates.filter((template) => {
      const record = asRecord(template);
      const isPipeline = Boolean(record.pipeline && typeof record.pipeline === 'object');
      const sameCollection = collection === 'all' || (collection === 'specialized') === isPipeline;
      const sameCategory = !categoryId || stringAt(template, 'categoryId', '') === categoryId;
      return (
        sameCollection &&
        sameCategory &&
        (!query || JSON.stringify(template).toLocaleLowerCase().includes(query))
      );
    });
  });

  const localPreflight = $derived(evaluateLocalPreflight(draft, activeTemplate));

  function queueSave(delay = 450): void {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      saveTimer = null;
      if (!draft || data.readOnly) return;
      if (busy || localActionBusy) {
        waitingToSave = true;
        return;
      }
      const snapshot = JSON.parse(JSON.stringify(draft)) as MotionDraft;
      latestSubmittedSignature = JSON.stringify(snapshot);
      saveStatus = 'Enregistrement du brouillon Motion…';
      onSave(snapshot, quality);
    }, delay);
  }

  function markDirty(): void {
    if (!draft) return;
    draft.updatedAt = `unix-ms:${Date.now()}`;
    dirty = true;
    saveStatus = 'Modifications en attente d’enregistrement…';
    queueSave();
  }

  async function runAction(method: string, params: Record<string, unknown> = {}): Promise<unknown> {
    if (busy || localActionBusy) return null;
    localActionBusy = true;
    actionError = '';
    actionStatus = '';
    actionResult = null;
    try {
      const result = await onAction(method, params);
      actionResult = result;
      if (method.endsWith('.prepare_preflight')) {
        engineStage = 'preflight';
        actionStatus = 'Précontrôle moteur terminé.';
      } else if (method.endsWith('.plan_render')) {
        engineStage = 'plan';
        actionStatus = 'Plan de rendu reçu. Vérifiez-le avant approbation.';
      } else if (method.endsWith('.approve_and_render')) {
        engineStage = 'render';
        actionStatus = 'Demande de rendu transmise.';
      } else {
        actionStatus = 'Action Motion terminée.';
      }
      return result;
    } catch (caught) {
      actionError = caught instanceof Error ? caught.message : String(caught);
      actionStatus = '';
      return null;
    } finally {
      localActionBusy = false;
      if (waitingToSave && !busy) {
        waitingToSave = false;
        queueSave(0);
      }
    }
  }

  function resizeSlots(target: number): MotionSlot[] {
    if (!draft) return [];
    const roles = stringsAt(activeTemplate, 'imageRoles');
    const slots = draft.slots.slice(0, target);
    while (slots.length < target) {
      const index = slots.length;
      slots.push(makeMotionSlot(draft.templateId || 'motion', index + 1, roles[index % Math.max(1, roles.length)] ?? 'Image'));
    }
    return reindexSlots(slots);
  }

  function changeDuration(value: number): void {
    if (!draft || !Number.isFinite(value)) return;
    const durationSeconds = Math.max(5, Math.min(180, Math.round(value)));
    draft.durationSeconds = durationSeconds;
    if (draft.imageMode === 'fixed-cadence') draft.slots = resizeSlots(durationSeconds * 2);
    markDirty();
  }

  function changeImageMode(imageMode: 'fixed-cadence' | 'provided-images'): void {
    if (!draft || draft.imageMode === imageMode) return;
    const currentSlots = draft.slots;
    const target = imageMode === 'fixed-cadence'
      ? draft.durationSeconds * 2
      : Math.max(1, currentSlots.filter((slot) => Boolean(slot.mediaId)).length);
    const roles = stringsAt(activeTemplate, 'imageRoles');
    const retained = imageMode === 'provided-images'
      ? currentSlots.filter((slot) => Boolean(slot.mediaId))
      : currentSlots;
    const slots = retained.slice(0, target);
    while (slots.length < target) {
      const index = slots.length;
      slots.push(makeMotionSlot(draft.templateId || 'motion', index + 1, roles[index % Math.max(1, roles.length)] ?? 'Image'));
    }
    draft.imageMode = imageMode;
    draft.slots = reindexSlots(slots);
    markDirty();
  }

  function addSlot(): void {
    if (!draft || draft.imageMode !== 'provided-images' || draft.slots.length >= 360) return;
    const roles = stringsAt(activeTemplate, 'imageRoles');
    const index = draft.slots.length;
    draft.slots.push(makeMotionSlot(draft.templateId || 'motion', index + 1, roles[index % Math.max(1, roles.length)] ?? 'Image'));
    markDirty();
  }

  function removeSlot(index: number): void {
    if (!draft || draft.imageMode !== 'provided-images' || draft.slots.length <= 1) return;
    draft.slots.splice(index, 1);
    draft.slots = reindexSlots(draft.slots);
    markDirty();
  }

  function moveSlot(index: number, offset: -1 | 1): void {
    if (!draft) return;
    const destination = index + offset;
    if (destination < 0 || destination >= draft.slots.length) return;
    [draft.slots[index], draft.slots[destination]] = [draft.slots[destination], draft.slots[index]];
    draft.slots = reindexSlots(draft.slots);
    markDirty();
  }

  async function chooseTemplate(templateId: string): Promise<void> {
    if (!draft || templateId === draft.templateId) return;
    await runAction('motion.template.switch', { templateId });
  }

  async function changeQuality(value: 'preview' | 'final'): Promise<void> {
    if (quality === value) return;
    quality = value;
    await runAction('motion.template.set_quality', { quality: value });
  }

  async function copyManifest(): Promise<void> {
    const manifest = await runAction('motion.template.copy_manifest');
    if (manifest === null) return;
    try {
      await navigator.clipboard.writeText(JSON.stringify(manifest, null, 2));
      actionStatus = 'Manifeste copié.';
    } catch (caught) {
      actionError = caught instanceof Error ? caught.message : 'Le presse-papiers n’est pas disponible.';
    }
  }

  async function copyRecipe(): Promise<void> {
    if (!draft || !activeTemplate) return;
    const recipe = buildAutomationRecipe(draft, activeTemplate);
    try {
      await navigator.clipboard.writeText(JSON.stringify(recipe, null, 2));
      actionError = '';
      actionStatus = 'Recette d’automatisation copiée.';
    } catch (caught) {
      actionError = caught instanceof Error ? caught.message : 'Le presse-papiers n’est pas disponible.';
    }
  }

  const motionArtifacts = $derived(data.artifacts.filter((artifact) => displayArtifact(artifact, 'toolId') === 'motion'));
</script>

{#if !draft}
  <div class="template-card muted">Le brouillon n’a pas pu être chargé.</div>
{:else}
  <div class="templates-view">
    {#if error || data.error || actionError}
      <div class="inline-error" role="alert">
        <span>{error ?? data.error ?? actionError}</span>
        <button class="btn sm" disabled={busy || localActionBusy} onclick={onRefresh}>Actualiser le brouillon</button>
      </div>
    {/if}

    <MotionTemplateCatalogCard
      {templates}
      {categories}
      {visibleTemplates}
      {activeTemplate}
      activeTemplateId={draft.templateId}
      {classicCount}
      {pipelineCount}
      disabled={busy || localActionBusy}
      pickerDisabled={busy || localActionBusy || dirty}
      bind:search
      bind:categoryId
      bind:collection
      onImportMedia={(kind) => void runAction('motion.template.import_media', { kind })}
      onChooseTemplate={(templateId) => void chooseTemplate(templateId)}
    />

    <section class="production-grid">
      <div class="template-card production-settings">
        <div class="section-title"><h2>Réglages de production</h2><span class="subtle">Brouillon sauvegardé automatiquement</span></div>
        <label class="field-stack"><span>Titre</span><input maxlength="160" bind:value={draft.title} oninput={markDirty} /></label>
        <div class="duration-field">
          <label for="motion-template-duration">Durée · secondes</label>
          <input id="motion-template-duration" type="range" min="5" max="180" value={draft.durationSeconds} oninput={(event) => changeDuration(Number(event.currentTarget.value))} />
          <input class="duration-number" type="number" min="5" max="180" value={draft.durationSeconds} oninput={(event) => changeDuration(Number(event.currentTarget.value))} aria-label="Durée en secondes" />
        </div>
        <div class="two-fields">
          <label class="field-stack"><span>Format vidéo</span><select bind:value={draft.format} oninput={markDirty}><option value="9:16">9:16</option><option value="16:9">16:9</option></select></label>
          <label class="field-stack"><span>Storyboard</span><select value={draft.imageMode} onchange={(event) => changeImageMode(event.currentTarget.value as 'fixed-cadence' | 'provided-images')}><option value="fixed-cadence">2 images/s</option><option value="provided-images">Images fournies</option></select></label>
        </div>
        <label class="field-stack"><span>Fond</span><select bind:value={draft.backgroundMode} oninput={markDirty}><option value="image-series">Série d’images</option><option value="video">Fond vidéo</option></select></label>
        <label class="toggle-field"><input type="checkbox" bind:checked={draft.showSubtitles} onchange={markDirty} /><span>Afficher le sous-titre</span></label>
        <label class="field-stack"><span>Sous-titre</span><input maxlength="600" bind:value={draft.subtitle} oninput={markDirty} /></label>
        <div class="two-fields">
          <label class="field-stack"><span>Accent · #RRGGBB</span><input maxlength="7" bind:value={draft.accent} oninput={markDirty} /></label>
          <label class="field-stack"><span>Fond · #RRGGBB</span><input maxlength="7" bind:value={draft.background} oninput={markDirty} /></label>
        </div>
        <label class="field-stack"><span>Texte d’automatisation</span><input maxlength="180" bind:value={draft.automationText} oninput={markDirty} /></label>
        <div class="two-fields anchor-variant">
          <label class="field-stack"><span>Repère</span><input maxlength="180" bind:value={draft.automationAnchor} oninput={markDirty} /></label>
          <label class="field-stack"><span>Variante · {draft.automationVariant}</span><input type="range" min="1" max="3" value={draft.automationVariant} oninput={(event) => { if (draft) { draft.automationVariant = Number(event.currentTarget.value); markDirty(); } }} /></label>
        </div>
        {#if draft.backgroundMode === 'video'}
          <div class="asset-line"><span>Vidéo : {draft.backgroundVideoName || 'aucune'}</span><button class="btn sm" disabled={busy || localActionBusy} onclick={() => void runAction('motion.template.import_media', { kind: 'video' })}>Vidéo de fond…</button></div>
          <label class="field-stack"><span>Durée vidéo · secondes</span><input type="number" min="0" max="180" step="0.1" bind:value={draft.backgroundVideoDurationSeconds} oninput={markDirty} /></label>
        {/if}
        {#if draft.voiceName}<div class="asset-line"><span>Audio : {draft.voiceName}</span><button class="btn sm" disabled={busy || localActionBusy} onclick={() => void runAction('motion.template.import_media', { kind: 'audio' })}>Audio / narration…</button></div>{/if}
        <div class="quality-field">
          <label for="motion-template-quality">Qualité de rendu</label>
          <select id="motion-template-quality" value={quality} disabled={busy || localActionBusy} onchange={(event) => void changeQuality(event.currentTarget.value as 'preview' | 'final')}>
            <option value="preview">Aperçu · 540p</option><option value="final">Final · 1080p</option>
          </select>
        </div>
        <div class="save-state" role="status">{saveStatus || (dirty ? 'Modifications en attente d’enregistrement…' : 'Brouillon Motion enregistré.')}</div>
      </div>

      <MotionTemplateStoryboardCard
        {draft}
        disabled={busy || localActionBusy}
        onAddSlot={addSlot}
        onRemoveSlot={removeSlot}
        onMoveSlot={moveSlot}
        onChooseSlotImage={(slotIndex) => void runAction('motion.template.import_media', { kind: 'image', slotIndex })}
        onExportSlotMedia={(slotIndex) => void runAction('motion.template.export_slot_media', { slotIndex })}
        onMarkDirty={markDirty}
      />
    </section>

    <section class="template-card preflight-card">
      <div class="section-title"><h2>Précontrôle local · {localPreflight.ready ? 'prêt' : 'à compléter'}</h2><span>{localPreflight.supplied} image(s) reçue(s) · cible {localPreflight.expected} · 30 fps</span></div>
      {#each localPreflight.blockers as blocker}<p class="validation-error">{blocker}</p>{/each}
      {#each localPreflight.warnings as warning}<p class="validation-warning">{warning}</p>{/each}
      <div class="preflight-actions">
        <button class="btn primary" disabled={!localPreflight.ready || busy || localActionBusy || dirty} onclick={() => void runAction('motion.template.prepare_preflight', { quality })}>Créer la demande v1 et précontrôler HyperFrames</button>
        <span>{#if dirty}Enregistrez d’abord le brouillon pour lancer le précontrôle.{:else if !localPreflight.ready}Complétez les éléments bloquants du storyboard.{/if}</span>
      </div>
    </section>

    <section class="template-card engine-card">
      <div class="section-title"><div><h2>Précontrôle moteur</h2><p>{actionStatus || 'Le précontrôle HyperFrames et le plan de rendu apparaîtront ici.'}</p></div>
        {#if engineStage === 'preflight'}<button class="btn sm" disabled={busy || localActionBusy || dirty} onclick={() => void runAction('motion.template.plan_render', { quality })}>Préparer le plan de rendu allowlisté…</button>{/if}
        {#if engineStage === 'plan'}<button class="btn sm primary" disabled={busy || localActionBusy || dirty} onclick={() => void runAction('motion.template.approve_and_render', { quality })}>Approuver le plan et lancer le rendu</button>{/if}
      </div>
      {#if actionResult}<pre class="action-receipt">{JSON.stringify(actionResult, null, 2)}</pre>{/if}
      {#if engineStage === 'plan'}<p class="validation-warning">Vérifiez le plan allowlisté avant de l’approuver.</p>{/if}
    </section>

    <section class="template-card output-card">
      <div class="output-actions">
        <button class="btn sm" disabled={busy || localActionBusy || dirty} onclick={() => void copyManifest()}>Copier le manifeste</button>
        <button class="btn sm" disabled={busy || localActionBusy || dirty} onclick={() => void runAction('motion.template.export_manifest')}>Enregistrer le manifeste dans les résultats</button>
        <button class="btn sm" onclick={() => void copyRecipe()}>Copier la recette d’automatisation</button>
        <button class="btn sm" disabled={busy || localActionBusy || dirty} onclick={() => void runAction('motion.template.export_recipe')}>Enregistrer la recette dans les résultats</button>
        <button class="btn sm" disabled>Historique Motion &gt;</button>
      </div>
      <div class="results-heading"><h2>Résultats Motion consultables · {motionArtifacts.length}</h2><button class="btn xs" disabled={busy || localActionBusy} onclick={onRefresh}>Actualiser</button></div>
      {#if motionArtifacts.length}
        <ul class="artifact-list">
          {#each motionArtifacts as artifact}
            <li><div><strong>{displayArtifact(artifact, 'name') || 'Résultat Motion'}</strong><small>{displayArtifact(artifact, 'kind')} · {displayArtifact(artifact, 'mimeType')}</small></div><span>{displayArtifact(artifact, 'artifactId')}</span></li>
          {/each}
        </ul>
        <p class="subtle preview-note">Aperçu vidéo : le pont UI v2 ne fournit pas encore de méthode pour ouvrir les médias d’un résultat.</p>
      {:else}
        <p class="empty-note">Aucun résultat Motion enregistré pour ce projet.</p>
      {/if}
    </section>
  </div>
{/if}

<style>
  .templates-view { display:grid; gap:12px; max-width:1500px; margin:0 auto; padding-bottom:18px; color:var(--text-primary); }
  .template-card { min-width:0; padding:16px; border-radius:13px; background:var(--bg-panel); box-shadow:0 10px 28px #0002; }
  .field-stack { display:grid; gap:5px; min-width:0; color:var(--text-secondary); font-size:12px; }
  input,select { min-width:0; border:1px solid color-mix(in srgb,var(--text-secondary) 18%,transparent); border-radius:8px; padding:8px 9px; color:var(--text-primary); background:var(--bg-elevated); font:inherit; }
  input[type=range] { padding:0; accent-color:var(--accent,#7ac8c5); }
  input[type=checkbox] { accent-color:var(--accent,#7ac8c5); }
  .output-actions { display:flex; flex-wrap:wrap; align-items:center; gap:6px; }
  .btn { border:1px solid color-mix(in srgb,var(--text-secondary) 17%,transparent); border-radius:8px; padding:7px 10px; color:var(--text-primary); background:var(--bg-elevated); cursor:pointer; font:inherit; font-size:12px; }
  .btn:hover:not(:disabled) { border-color:color-mix(in srgb,var(--accent,#7ac8c5) 62%,transparent); }
  .btn:disabled { cursor:not-allowed; opacity:.48; }
  .btn.primary { border-color:transparent; color:var(--bg-app); background:var(--accent,#7ac8c5); font-weight:700; }
  .btn.xs { padding:5px 8px; font-size:11px; }
  .subtle { color:var(--text-secondary); font-size:11px; }
  .validation-warning { color:var(--status-warning,#edc47b)!important; }
  .production-grid { display:grid; grid-template-columns:minmax(320px,.88fr) minmax(460px,1.12fr); gap:12px; align-items:start; }
  .section-title { display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:8px; margin-bottom:12px; }
  h2 { margin:0; font-size:15px; }
  .section-title p { margin:5px 0 0; color:var(--text-secondary); font-size:11px; }
  .production-settings { display:grid; gap:10px; }
  .production-settings .section-title { margin-bottom:0; }
  .duration-field { display:grid; grid-template-columns:auto minmax(90px,1fr) 66px; gap:9px; align-items:center; color:var(--text-secondary); font-size:12px; }
  .duration-number { width:66px; }
  .two-fields { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:9px; }
  .toggle-field { display:flex; align-items:center; gap:8px; color:var(--text-primary); font-size:12px; }
  .toggle-field input { width:15px; height:15px; }
  .anchor-variant input[type=range] { min-height:34px; }
  .asset-line,.quality-field { display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:8px; color:var(--text-secondary); font-size:12px; }
  .quality-field select { min-width:150px; }
  .save-state { color:var(--text-secondary); font-size:11px; }
  .preflight-card h2,.engine-card h2 { font-size:15px; }
  .preflight-card .section-title span { color:var(--text-secondary); font-size:11px; }
  .validation-error,.validation-warning { margin:5px 0; font-size:12px; }
  .validation-error { color:var(--status-error,#ffaaa5); }
  .preflight-actions { display:flex; flex-wrap:wrap; align-items:center; gap:10px; margin-top:10px; }
  .preflight-actions span { color:var(--text-secondary); font-size:11px; }
  .engine-card .section-title { align-items:flex-start; }
  .engine-card .section-title p { max-width:800px; }
  .action-receipt { max-height:250px; overflow:auto; margin:8px 0 0; padding:10px; border-radius:8px; background:var(--bg-app); font-size:10px; white-space:pre-wrap; overflow-wrap:anywhere; }
  .output-card { display:grid; gap:12px; }
  .output-actions { padding-bottom:10px; border-bottom:1px solid color-mix(in srgb,var(--text-secondary) 12%,transparent); }
  .results-heading { display:flex; align-items:center; justify-content:space-between; gap:8px; }
  .results-heading h2 { font-size:14px; }
  .artifact-list { display:grid; gap:6px; margin:0; padding:0; list-style:none; }
  .artifact-list li { display:flex; align-items:center; justify-content:space-between; gap:10px; padding:9px; border-radius:8px; background:var(--bg-app); font-size:11px; }
  .artifact-list li div { display:grid; gap:3px; }
  .artifact-list small,.artifact-list li > span { color:var(--text-secondary); font-size:10px; overflow-wrap:anywhere; }
  .preview-note { margin:0; }
  .empty-note { padding:10px; color:var(--text-secondary); font-size:12px; }
  .inline-error { display:flex; align-items:center; justify-content:space-between; gap:12px; padding:10px 12px; border-radius:9px; color:var(--status-error,#ffaaa5); background:color-mix(in srgb,var(--status-error,#ff7068) 10%,var(--bg-panel)); font-size:12px; }
  .muted { color:var(--text-secondary); }
  @media(max-width:1050px) { .production-grid { grid-template-columns:1fr; } }
  @media(max-width:650px) { .template-card { padding:12px; } .two-fields { grid-template-columns:1fr; } .duration-field { grid-template-columns:auto 1fr 62px; } .inline-error { align-items:flex-start; flex-direction:column; } }
</style>
