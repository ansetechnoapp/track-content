<script lang="ts">
  import Icon from '../Icon.svelte';
  import PlannerReferenceTriTierBoard from './PlannerReferenceTriTierBoard.svelte';
  import PlannerReviewPolicyBar from './PlannerReviewPolicyBar.svelte';
  import VisionMissionQueuePanel from '../vision/VisionMissionQueuePanel.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { skillsHub } from '../../lib/skillsHub.svelte';
  import {
    defaultCadenceForTier,
    defaultLangForTier,
    type ReferenceTier,
  } from '../../lib/referenceTiers';
  import { app } from '../../lib/state.svelte';
  import { visionMissions } from '../../lib/visionMissions.svelte';
  import { voiceStudio } from '../../lib/voiceStudio.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import '../../styles/planner-niche-forge.css';

  const activeChannelId = $derived(workspaceHub.activeChannel?.channelId ?? '');

  const nicheVoice = $derived(
    voiceStudio.channelVoiceChannelId === activeChannelId ? voiceStudio.channelVoicePrimary : [],
  );
  const nicheFallback = $derived(
    voiceStudio.channelVoiceChannelId === activeChannelId ? voiceStudio.channelVoiceFallback : null,
  );

  $effect(() => {
    if (!activeChannelId) return;
    voiceStudio.initListeners();
    void voiceStudio.loadChannelVoiceRoster(activeChannelId);
    void visionMissions.refreshFreshness(activeChannelId);
  });

  let rawText = $state('');
  let syncAfter = $state(true);
  let selectedImportTier = $state<ReferenceTier>('us_vanguard');
  let cadenceInput = $state('');

  const studyPack = $derived(activePlanner.studyPack);
  const style = $derived(activePlanner.forgeStyle);
  const skills = $derived(activePlanner.forgeSkills);
  const template = $derived(activePlanner.template);
  const report = $derived(activePlanner.batchImportReport);
  const locked = $derived(workspaceHub.locked);
  const creatorCount = $derived(activePlanner.forgeSummary?.creatorCount ?? 0);
  const ready = $derived(
    activePlanner.creatorsHealth?.readyForTriTierSynthesis ??
      studyPack?.readyForMultiCreatorSynthesis ??
      creatorCount >= 2,
  );
  const canImport = $derived(
    rawText.trim().length > 0 && !activePlanner.importingChannels && !locked,
  );
  const gateCount = $derived(
    template ? template.steps.filter((step) => step.requiresHumanGate).length : 0,
  );
  const freshness = $derived(visionMissions.freshness);

  function importGroup(): void {
    if (!canImport) return;
    const parsed = Number.parseInt(cadenceInput.trim(), 10);
    const cadenceTargetDays =
      Number.isFinite(parsed) && parsed >= 1 && parsed <= 90 ? parsed : undefined;
    void activePlanner
      .importChannelsBatch(rawText, syncAfter, {
        referenceTier: selectedImportTier,
        marketLang: defaultLangForTier(selectedImportTier),
        cadenceTargetDays,
      })
      .then((result) => {
        if (result) {
          rawText = '';
          cadenceInput = '';
        }
      })
      .catch(() => undefined);
  }

  function compileTemplate(): void {
    if (activePlanner.compilingTemplate || locked) return;
    void activePlanner.compileTemplateAuto();
  }

  function copyStudyPack(): void {
    app.copyText(
      'track-content-desktop niche-forge study-pack --window-days 180',
      'Commande study-pack copiée.',
    );
  }

  function statusTone(status: string): string {
    if (status === 'ready') return 'ok';
    if (status === 'needs_refresh') return 'warn';
    return 'idle';
  }
</script>

{#if activeChannelId}
  <PlannerReviewPolicyBar scope="channel" channelId={activeChannelId} compact />
{/if}

<div class="pnf">
  {#if activeChannelId}
    <div class="pnf-voice-cast" title="Casting vocal de la niche (réglable dans Studio → Audio → Voix)">
      <span class="pnf-badge {nicheVoice.length > 0 ? 'ok' : 'idle'}">
        {nicheVoice[0] ? `Voix #1 · ${nicheVoice[0].label}` : 'Voix de niche non castée'}
      </span>
      <span class="pnf-badge">Top {nicheVoice.length}/{voiceStudio.channelVoiceMaxPrimary}</span>
      <span class="pnf-badge {nicheFallback ? '' : 'idle'}">
        {nicheFallback ? `Secours Edge · ${nicheFallback.label}` : 'Sans secours Edge'}
      </span>
      {#if freshness}
        <span
          class="pnf-badge {freshness.needsRefresh ? 'warn' : 'ok'}"
          title={freshness.reasons.join(' · ') || 'Cache d’inspiration multi-créateurs à jour'}
        >
          {freshness.needsRefresh
            ? `Inspiration Vision : rafraîchissement conseillé (${freshness.distinctCreatorCount}/3 créateurs)`
            : `Inspiration Vision à jour · ${freshness.ageDays ?? 0} j`}
        </span>
      {/if}
      <button
        type="button"
        class="pnf-btn"
        disabled={locked || visionMissions.busyAction !== null}
        onclick={() => void visionMissions.auditActiveNiche(activeChannelId)}
      >
        <Icon name="sparkles" size={12} />
        {visionMissions.busyAction === 'niche_inspiration'
          ? 'Analyse…'
          : '✦ Inspiration Cloud (Top 3)'}
      </button>
    </div>
  {/if}

  <section class="pnf-island">
    <header class="pnf-head">
      <div class="pnf-head-main">
        <span class="pnf-eyebrow"><Icon name="link" size={11} /> Zone express</span>
        <h2 class="pnf-title">Constituer le groupe de chaînes de la niche</h2>
      </div>
      <span class="pnf-badge {ready ? 'ok' : 'warn'}">
        {ready
          ? 'Prêt pour synthèse multi-créateurs'
          : creatorCount >= 2
            ? 'Tri-Pôles à équilibrer'
            : 'Ajoutez une chaîne de plus'}
      </span>
    </header>

    <div class="pnf-tier-picker" role="radiogroup" aria-label="Pôle de destination de l'import">
      <button
        type="button"
        role="radio"
        aria-checked={selectedImportTier === 'local_leaders'}
        class="pnf-tier-seg {selectedImportTier === 'local_leaders' ? 'is-active' : ''}"
        disabled={locked}
        onclick={() => (selectedImportTier = 'local_leaders')}
      >
        1. Marché FR
      </button>
      <button
        type="button"
        role="radio"
        aria-checked={selectedImportTier === 'us_vanguard'}
        class="pnf-tier-seg {selectedImportTier === 'us_vanguard' ? 'is-active' : ''}"
        disabled={locked}
        onclick={() => (selectedImportTier = 'us_vanguard')}
      >
        2. Avant-Garde US (≤ 7j)
      </button>
      <button
        type="button"
        role="radio"
        aria-checked={selectedImportTier === 'rising_challengers'}
        class="pnf-tier-seg {selectedImportTier === 'rising_challengers' ? 'is-active' : ''}"
        disabled={locked}
        onclick={() => (selectedImportTier = 'rising_challengers')}
      >
        3. En Croissance
      </button>
      <label class="pnf-cadence-field">
        <span>Cadence cible (j)</span>
        <input
          type="number"
          min="1"
          max="90"
          bind:value={cadenceInput}
          placeholder={String(defaultCadenceForTier(selectedImportTier))}
          disabled={locked}
        />
      </label>
    </div>

    <textarea
      class="pnf-input"
      rows="3"
      bind:value={rawText}
      placeholder="Collez 3 à 8 liens de chaînes YouTube ou @handles (un par ligne ou séparés par virgule)..."
      disabled={activePlanner.importingChannels || locked}
    ></textarea>

    <div class="pnf-actions">
      <label class="pnf-check">
        <input type="checkbox" bind:checked={syncAfter} disabled={locked} />
        <span>Synchroniser les vidéos après import</span>
      </label>
      <button type="button" class="pnf-btn primary" disabled={!canImport} onclick={importGroup}>
        <Icon name={activePlanner.importingChannels ? 'loader' : 'plus'} size={12} />
        {activePlanner.importingChannels ? 'Import en cours…' : 'Importer le groupe'}
      </button>
    </div>

    {#if report}
      <div class="pnf-report">
        <span class="pnf-pill ok">+{report.addedCount} ajoutée(s)</span>
        <span class="pnf-pill">{report.existingCount} déjà suivie(s)</span>
        <span class="pnf-pill {report.failedCount > 0 ? 'warn' : ''}">
          {report.failedCount} ignorée(s)/invalide(s)
        </span>
        {#if report.syncWarnings.length > 0}
          <span class="pnf-pill warn">{report.syncWarnings.length} avertissement(s)</span>
        {/if}
      </div>
      {#if report.items.length > 0}
        <div class="pnf-report">
          {#each report.items as item, index (index)}
            <span class="pnf-pill {item.status === 'added' ? 'ok' : item.status === 'failed' ? 'warn' : 'idle'}" title={item.error ? `${item.input}: ${item.error}` : item.input}>
              {item.title || item.input} · {item.status}{item.error ? `: ${item.error}` : ''}
            </span>
          {/each}
        </div>
      {/if}
    {/if}
  </section>

  {#if activeChannelId}
    <section class="pnf-island pnf-island-wide">
      <VisionMissionQueuePanel scope="niche" channelId={activeChannelId} compact={true} />
    </section>
  {/if}

  <section class="pnf-island pnf-island-wide">
    <PlannerReferenceTriTierBoard {locked} />
  </section>

  <section class="pnf-island">
    <header class="pnf-head">
      <div class="pnf-head-main">
        <span class="pnf-eyebrow"><Icon name="sparkles" size={11} /> Style personnalisé</span>
        <h2 class="pnf-title">{style?.title || 'Style personnalisé multi-créateurs'}</h2>
      </div>
      {#if style}
        {#if style.domainArchetype}
          <span class="pnf-pill">Domaine : {style.domainArchetype}</span>
        {/if}
        <span class="pnf-pill">v{style.version}</span>
        <span class="pnf-badge {statusTone(style.status)}">{style.status}</span>
      {/if}
    </header>

    {#if style}
      <p class="pnf-note">{style.editorialIdentity || 'Identité éditoriale à préciser.'}</p>

      {#if style.styleVariations && style.styleVariations.length > 0}
        <div class="pnf-sources">
          {#each style.styleVariations as variation (variation.variationId)}
            <span class="pnf-source">
              <b>{variation.title}</b>
              <em>{variation.variationId}</em>
            </span>
          {/each}
        </div>
      {/if}

      <div class="pnf-sources">
        {#each style.sourceCreators as source (source.creatorId)}
          <span class="pnf-source">
            <b>{source.creatorTitle}</b>
            {#if source.adoptedStrengths && source.adoptedStrengths.length > 0}
              <em>{source.adoptedStrengths.slice(0, 2).join(' · ')}</em>
            {/if}
          </span>
        {/each}
      </div>

      <div class="pnf-markers">
        <div class="pnf-marker"><span>Hook</span><b>{style.hookFormula.targetDurationSec} s</b></div>
        <div class="pnf-marker">
          <span>Pacing / max statique</span>
          <b>{style.pacingRules.targetCutIntervalSec} / {style.pacingRules.maxStaticSpanSec} s</b>
        </div>
        <div class="pnf-marker"><span>LUFS</span><b>{style.audioSignature.targetLufs}</b></div>
        <div class="pnf-marker">
          <span>World</span><b>{style.visualGrammar.defaultWorldId ?? '—'}</b>
        </div>
        <div class="pnf-marker">
          <span>Arc</span><b>{style.narrativeArc.actStructure.length} acte(s)</b>
        </div>
        <div class="pnf-marker">
          <span>Miniature</span><b>{style.thumbnailFormula.maxWords} mots</b>
        </div>
      </div>

      {#if style.avoidRules.length > 0}
        <div class="pnf-rules">
          {#each style.avoidRules.slice(0, 4) as rule (rule)}
            <span class="pnf-rule">✕ {rule}</span>
          {/each}
          {#if style.avoidRules.length > 4}
            <span class="pnf-pill">+{style.avoidRules.length - 4}</span>
          {/if}
        </div>
      {/if}

      <div class="pnf-actions end">
        <span class="pnf-badge ok">ADN auto-synchronisé</span>
      </div>
    {:else}
      <p class="pnf-note">
        Style synthétisé automatiquement par l’agent Architecte à partir de tous les créateurs
        du groupe. Aucun clone d’un seul créateur : la niche garde son identité propre.
      </p>
      <div class="pnf-actions end">
        <button type="button" class="pnf-btn" onclick={copyStudyPack}>
          <Icon name="copy" size={12} /> Copier study-pack
        </button>
      </div>
    {/if}
  </section>

  <section class="pnf-island">
    <header class="pnf-head">
      <div class="pnf-head-main">
        <span class="pnf-eyebrow"><Icon name="layers" size={11} /> Skills &amp; gabarit</span>
        <h2 class="pnf-title">Niche Skill Pack et Gabarit de Plan</h2>
        <button
          type="button"
          class="pnf-btn"
          onclick={() => app.openScreen('skills_hub')}
        >
          <Icon name="book" size={12} /> Hub Skills
        </button>
      </div>
      <span class="pnf-pill">{skills.length} skill(s)</span>
    </header>

    {#if skills.length === 0}
      <p class="pnf-empty">Aucun Niche Skill compilé pour cette niche.</p>
    {:else}
      <ul class="pnf-skills">
        {#each skills as skill (skill.skillId)}
          <li class="pnf-skill">
            <div class="pnf-skill-head">
              <span class="pnf-skill-title">{skill.title}</span>
              <span class="pnf-pill">{skill.phase}</span>
              <span class="pnf-pill">{skill.slug}</span>
              <span class="pnf-pill">P{skill.priority}</span>
              <span class="pnf-pill {skill.enabled ? 'ok' : 'idle'}">
                {skill.enabled ? 'actif' : 'inactif'}
              </span>
              {#if skill.extendsGlobalSkills && skill.extendsGlobalSkills.length > 0}
                {#each skill.extendsGlobalSkills as globalSlug (globalSlug)}
                  <button
                    type="button"
                    class="pnf-pill pnf-pill-link"
                    title="Ouvrir la fiche du Skill Global dans le Hub Skills"
                    onclick={() => void skillsHub.openGlobalSkill(globalSlug)}
                  >
                    Global · {globalSlug}
                  </button>
                {/each}
              {/if}
            </div>
            <div class="pnf-rules">
              {#each skill.rules.slice(0, 4) as rule (rule)}
                <span class="pnf-rule">• {rule}</span>
              {/each}
              {#if skill.rules.length > 4}
                <span class="pnf-pill">+{skill.rules.length - 4}</span>
              {/if}
            </div>
            <span class="pnf-counts">{skill.autoChecks.length} auto-checks</span>
          </li>
        {/each}
      </ul>
    {/if}

    <div class="pnf-template">
      <div class="pnf-template-main">
        <span class="pnf-eyebrow"><Icon name="template" size={11} /> Gabarit de plan compilé</span>
        <span class="pnf-template-title">
          {template
            ? `v${template.version} · ${template.steps.length} étapes`
            : 'À compiler · 19 étapes prévues'}
        </span>
        <span class="pnf-counts">
          {#if template}
            {gateCount} étape(s) à validation humaine (◆)
          {:else}
            Le gabarit sera compilé automatiquement à l’init du plan.
          {/if}
        </span>
      </div>
      <button
        type="button"
        class="pnf-btn primary"
        disabled={activePlanner.compilingTemplate || locked}
        onclick={compileTemplate}
      >
        <Icon name={activePlanner.compilingTemplate ? 'loader' : 'refresh'} size={12} />
        {activePlanner.compilingTemplate ? 'Compilation…' : 'Recompiler le gabarit auto'}
      </button>
    </div>
  </section>
</div>
