<script lang="ts">
  import { onDestroy } from 'svelte';
  import { app } from '../../lib/state.svelte';
  import { bridge } from '../../lib/ipc';
  import { MotionStore } from '../../lib/motion.svelte';
  import MotionSequencesView from './MotionSequencesView.svelte';
  import MotionTemplatesView from './MotionTemplatesView.svelte';
  import MotionWorldsView from './MotionWorldsView.svelte';

  const motion = new MotionStore();
  let loadedProjectId = '';
  const unsubscribe = bridge.onEvent((event, payload) => {
    if (event === 'motion.updated' && (payload as { projectId?: string })?.projectId === loadedProjectId) {
      void motion.load(loadedProjectId);
    }
  });
  onDestroy(unsubscribe);

  $effect(() => {
    const projectId = app.activeProject.projectId;
    loadedProjectId = projectId;
    void motion.load(projectId);
  });

  async function selectMode(mode: 'sequences' | 'templates' | 'worlds'): Promise<void> {
    try { await motion.setMode(mode); }
    catch (error) { motion.error = error instanceof Error ? error.message : String(error); }
  }

  function chooseProject(): void {
    app.openProjectsSidebar();
  }
</script>

<section class="motion-screen">
  <header class="motion-heading">
    <div><div class="panel-eyebrow">Bibliothèque réutilisable</div><h1>Bibliothèque Motion</h1></div>
    <div style="display:flex; align-items:center; gap:8px; flex-wrap:wrap;">
      <button type="button" class="btn sm primary" onclick={() => app.openStudioView('timeline')}>Ouvrir Motion &amp; Vector (Studio)</button>
      <nav class="mode-switch" aria-label="Espace Motion">
        <button class:active={motion.data?.mode === 'sequences' || !motion.data?.mode} onclick={() => void selectMode('sequences')}>Séquences · {motion.data?.sequenceCatalog?.sequences?.length ?? 53}</button>
        <button class:active={motion.data?.mode === 'templates'} onclick={() => void selectMode('templates')}>Templates vidéo · {motion.data?.templateCatalog?.templates?.length ?? 123}</button>
        <button class:active={motion.data?.mode === 'worlds'} onclick={() => void selectMode('worlds')}>Ambiances (Worlds) · {motion.data?.worldCatalog?.length ?? 8}</button>
      </nav>
    </div>
  </header>

  {#if motion.busy && !motion.data}
    <div class="motion-card muted">Chargement du brouillon Motion depuis SQLite…</div>
  {:else if !motion.data?.project}
    <section class="motion-card context-required">
      <div class="panel-eyebrow">CONTEXTE REQUIS</div>
      <h2>Aucun projet Motion actif</h2>
      <p>Les séquences et le brouillon Motion sont enregistrés séparément pour chaque projet. Aucun projet n’est sélectionné.</p>
      <button class="btn primary" onclick={chooseProject}>Choisir un projet natif…</button>
    </section>
  {:else}
    <div class="motion-project-line">
      <strong>{motion.data.project.title}</strong>
      <span>projectId : {motion.data.project.projectId} · draftId CapCut : {motion.data.project.draftId ?? 'aucun'}</span>
    </div>
    {#if motion.error || motion.data.error}
      <div class="motion-error" role="alert">
        <span>{motion.error ?? motion.data.error}</span>
        <button class="btn sm" onclick={() => void motion.load(motion.data?.project?.projectId ?? '')}>Réessayer l’opération Motion</button>
      </div>
    {/if}
    {#if motion.data.mode === 'worlds'}
      <MotionWorldsView worlds={motion.data.worldCatalog ?? []} />
    {:else if motion.data.mode === 'templates'}
      <MotionTemplatesView data={motion.data} busy={motion.busy} error={motion.error}
        onSave={(draft: unknown, quality: 'preview' | 'final') => void motion.saveTemplate(draft, quality)}
        onAction={(method: string, params?: Record<string, unknown>) => motion.action(method, params)}
        onRefresh={() => void motion.load(motion.data?.project?.projectId ?? '')} />
    {:else}
      <MotionSequencesView data={motion.data} busy={motion.busy} error={motion.error}
        onSave={(snapshot: unknown) => void motion.saveSequence(snapshot)}
        onAction={(method: string, params?: Record<string, unknown>) => motion.action(method, params)}
        onRefresh={() => void motion.load(motion.data?.project?.projectId ?? '')} />
    {/if}
  {/if}
</section>

<style>
  .motion-screen { height:100%; min-height:0; overflow:auto; padding:20px 24px 28px; color:var(--text-primary); }
  .motion-heading { display:flex; align-items:center; justify-content:space-between; gap:16px; margin:0 auto 16px; max-width:1500px; }
  h1 { margin:2px 0 0; font-size:24px; }
  .mode-switch { display:flex; gap:5px; padding:4px; border-radius:12px; background:var(--bg-panel); }
  .mode-switch button { border:0; border-radius:8px; padding:8px 12px; color:var(--text-secondary); background:transparent; cursor:pointer; font:inherit; }
  .mode-switch button.active { color:var(--text-primary); background:var(--bg-surface); box-shadow:0 4px 14px #0003; }
  .motion-card { max-width:1500px; margin:0 auto; padding:22px; border-radius:14px; background:var(--bg-panel); box-shadow:0 14px 36px #0002; }
  .context-required { max-width:720px; margin:10vh auto; }
  .context-required h2 { margin:8px 0; }
  .context-required p { max-width:560px; color:var(--text-secondary); line-height:1.55; }
  .motion-project-line { max-width:1500px; margin:0 auto 12px; display:flex; flex-wrap:wrap; gap:6px 16px; color:var(--text-secondary); font-size:12px; }
  .motion-project-line strong { color:var(--text-primary); }
  .motion-error { max-width:1500px; margin:0 auto 12px; display:flex; align-items:center; justify-content:space-between; gap:12px; padding:10px 14px; border-radius:10px; color:var(--error); background:color-mix(in srgb,var(--error) 12%,var(--bg-panel)); }
  @media(max-width:760px) { .motion-screen { padding:14px; } .motion-heading { align-items:flex-start; flex-direction:column; } .mode-switch { width:100%; } .mode-switch button { flex:1; } }
</style>
