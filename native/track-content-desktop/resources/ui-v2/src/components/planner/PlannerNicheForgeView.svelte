<script lang="ts">
  import Icon from '../Icon.svelte';
  import { activePlanner } from '../../lib/activePlanner.svelte';
  import { app } from '../../lib/state.svelte';
  import { workspaceHub } from '../../lib/workspaceHub.svelte';
  import '../../styles/planner-niche-forge.css';

  let rawText = $state('');
  let syncAfter = $state(true);

  interface CreatorCard {
    id: string;
    title: string;
    handle: string;
    avatarUrl: string;
    videoCount: number;
    patternCount: number;
    samples: string[];
  }

  const studyPack = $derived(activePlanner.studyPack);
  const style = $derived(activePlanner.forgeStyle);
  const skills = $derived(activePlanner.forgeSkills);
  const template = $derived(activePlanner.template);
  const report = $derived(activePlanner.batchImportReport);
  const locked = $derived(workspaceHub.locked);
  const creatorCount = $derived(activePlanner.forgeSummary?.creatorCount ?? 0);
  const ready = $derived(creatorCount >= 2);
  const canImport = $derived(
    rawText.trim().length > 0 && !activePlanner.importingChannels && !locked,
  );
  const creatorCards = $derived<CreatorCard[]>(
    studyPack && studyPack.creators.length > 0
      ? studyPack.creators.map((bundle) => ({
          id: bundle.creator.creatorId,
          title: bundle.creator.title,
          handle: bundle.creator.handle,
          avatarUrl: bundle.creator.avatarUrl,
          videoCount: bundle.topVideos.length,
          patternCount: bundle.patterns.length,
          samples: bundle.topVideos.slice(0, 2).map((video) => video.title),
        }))
      : activePlanner.creators.map((creator) => ({
          id: creator.creatorId,
          title: creator.title,
          handle: creator.handle,
          avatarUrl: creator.avatarUrl,
          videoCount: 0,
          patternCount: 0,
          samples: [],
        })),
  );
  const gateCount = $derived(
    template ? template.steps.filter((step) => step.requiresHumanGate).length : 0,
  );

  function initial(title: string): string {
    return title.trim().slice(0, 1).toUpperCase() || '?';
  }

  function importGroup(): void {
    if (!canImport) return;
    void activePlanner
      .importChannelsBatch(rawText, syncAfter)
      .then((result) => {
        if (result) rawText = '';
      })
      .catch(() => undefined);
  }

  function syncDna(): void {
    if (activePlanner.syncingDna || locked) return;
    void activePlanner.syncDnaFromStyle();
  }

  function compileTemplate(): void {
    if (activePlanner.compilingTemplate || locked) return;
    void activePlanner.compileTemplateAuto();
  }

  function copyStudyPack(): void {
    app.copyText('track-content-desktop niche-forge study-pack', 'Commande study-pack copiée.');
  }

  function statusTone(status: string): string {
    if (status === 'ready') return 'ok';
    if (status === 'needs_refresh') return 'warn';
    return 'idle';
  }
</script>

<div class="pnf">
  <section class="pnf-island">
    <header class="pnf-head">
      <div class="pnf-head-main">
        <span class="pnf-eyebrow"><Icon name="link" size={11} /> Zone express</span>
        <h2 class="pnf-title">Constituer le groupe de chaînes de la niche</h2>
      </div>
      <span class="pnf-badge {ready ? 'ok' : 'warn'}">
        {ready ? 'Prêt pour synthèse multi-créateurs' : 'Ajoutez une chaîne de plus'}
      </span>
    </header>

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

  <section class="pnf-island">
    <header class="pnf-head">
      <div class="pnf-head-main">
        <span class="pnf-eyebrow"><Icon name="node" size={11} /> Constellation</span>
        <h2 class="pnf-title">Créateurs étudiés</h2>
      </div>
      <span class="pnf-pill">{creatorCards.length} chaîne(s)</span>
    </header>

    {#if creatorCards.length === 0}
      <p class="pnf-empty">
        Aucun créateur étudié pour l’instant. Collez des liens de chaînes dans la zone express
        ci-dessus : la constellation se dessine dès le premier import.
      </p>
    {:else}
      <div class="pnf-grid">
        {#each creatorCards as card (card.id)}
          <article class="pnf-creator">
            {#if card.avatarUrl}
              <img class="pnf-avatar" src={card.avatarUrl} alt="" loading="lazy" />
            {:else}
              <span class="pnf-avatar fallback">{initial(card.title)}</span>
            {/if}
            <div class="pnf-creator-body">
              <span class="pnf-creator-name">{card.title}</span>
              {#if card.handle}
                <span class="pnf-handle">@{card.handle.replace(/^@/, '')}</span>
              {/if}
              <span class="pnf-counts">
                {card.videoCount} vidéo(s) étalons · {card.patternCount} pattern(s)
              </span>
              {#each card.samples as sample (sample)}
                <span class="pnf-sample">{sample}</span>
              {/each}
            </div>
          </article>
        {/each}
      </div>
    {/if}
  </section>

  <section class="pnf-island">
    <header class="pnf-head">
      <div class="pnf-head-main">
        <span class="pnf-eyebrow"><Icon name="sparkles" size={11} /> Style personnalisé</span>
        <h2 class="pnf-title">{style?.title || 'Style personnalisé multi-créateurs'}</h2>
      </div>
      {#if style}
        <span class="pnf-pill">v{style.version}</span>
        <span class="pnf-badge {statusTone(style.status)}">{style.status}</span>
      {/if}
    </header>

    {#if style}
      <p class="pnf-note">{style.editorialIdentity || 'Identité éditoriale à préciser.'}</p>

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
        <button
          type="button"
          class="pnf-btn primary"
          disabled={activePlanner.syncingDna || locked}
          onclick={syncDna}
        >
          <Icon name={activePlanner.syncingDna ? 'loader' : 'refresh'} size={12} />
          {activePlanner.syncingDna ? 'Synchronisation…' : 'Synchroniser ADN'}
        </button>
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
            : 'À compiler · 18 étapes prévues'}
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
