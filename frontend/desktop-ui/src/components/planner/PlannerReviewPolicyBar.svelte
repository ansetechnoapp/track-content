<script lang="ts">
  import { rpc } from '../../lib/ipc';
  import type { StoryboardPauseMode } from '../../lib/storyboardTypes';
  import { visionMissions } from '../../lib/visionMissions.svelte';

  type Scope = 'global' | 'channel' | 'project';
  type ReviewMode = 'every_5min' | 'custom_interval' | 'full_auto_end_review';
  type HookAuditMode = 'off' | 'auto' | 'require';

  interface ReviewPolicy {
    mode: ReviewMode;
    intervalSec: number;
    fullAutoKeepInitialAngleGate: boolean;
    silentSelfAuditHook30s: boolean;
    keepFinalExportGate: boolean;
    pauseAfterStoryboard?: boolean;
    storyboardPauseMode?: StoryboardPauseMode;
  }

  let {
    scope,
    projectId = '',
    channelId = '',
    compact = false,
  }: {
    scope: Scope;
    projectId?: string;
    channelId?: string;
    compact?: boolean;
  } = $props();

  let policy = $state<ReviewPolicy>({
    mode: 'every_5min',
    intervalSec: 300,
    fullAutoKeepInitialAngleGate: true,
    silentSelfAuditHook30s: true,
    keepFinalExportGate: true,
    pauseAfterStoryboard: false,
    storyboardPauseMode: 'off',
  });
  let customMinutes = $state(5);
  let busy = $state(false);
  let savedHint = $state('');

  const sbMode = $derived<StoryboardPauseMode>(
    policy.storyboardPauseMode ?? (policy.pauseAfterStoryboard ? 'full_board' : 'off'),
  );
  const hookMode = $derived<HookAuditMode>(visionMissions.policy.hookAuditMode);

  async function loadPolicy() {
    try {
      const res = (await rpc('active_planner.review_policy.get', {
        scope,
        projectId: projectId || undefined,
        channelId: channelId || undefined,
      })) as { effectivePolicy?: ReviewPolicy };
      if (res?.effectivePolicy) {
        policy = res.effectivePolicy;
        customMinutes = Math.max(1, Math.min(30, Math.round((policy.intervalSec || 300) / 60)));
      }
      await visionMissions.refresh({ projectId: projectId || undefined });
    } catch {
      // Fallback to default state
    }
  }

  async function savePolicy(next: ReviewPolicy) {
    busy = true;
    savedHint = '';
    try {
      const res = (await rpc('active_planner.review_policy.set', {
        scope,
        projectId: projectId || undefined,
        channelId: channelId || undefined,
        policy: next,
      })) as { effectivePolicy?: ReviewPolicy };
      if (res?.effectivePolicy) {
        policy = res.effectivePolicy;
      } else {
        policy = next;
      }
      savedHint = 'Enregistré';
    } finally {
      busy = false;
    }
  }

  function selectMode(mode: ReviewMode) {
    const intervalSec =
      mode === 'custom_interval' ? Math.max(1, Math.min(30, customMinutes)) * 60 : 300;
    void savePolicy({ ...policy, mode, intervalSec });
  }

  function selectStoryboardMode(storyboardPauseMode: StoryboardPauseMode) {
    void savePolicy({
      ...policy,
      storyboardPauseMode,
      pauseAfterStoryboard: storyboardPauseMode !== 'off',
    });
  }

  function selectHookAuditMode(nextMode: HookAuditMode) {
    const targetScope = scope === 'project' && projectId ? 'project' : 'global';
    void visionMissions
      .updatePolicy(
        targetScope,
        { hookAuditMode: nextMode },
        targetScope === 'project' ? projectId : undefined,
      )
      .then(() => {
        savedHint = 'Enregistré';
      });
  }

  function onMinutesChange(e: Event) {
    const val = Number((e.currentTarget as HTMLInputElement).value);
    customMinutes = Number.isFinite(val) ? Math.max(1, Math.min(30, Math.round(val))) : 5;
    if (policy.mode === 'custom_interval') {
      void savePolicy({ ...policy, intervalSec: customMinutes * 60 });
    }
  }

  function toggleInitialAngleGate() {
    void savePolicy({
      ...policy,
      fullAutoKeepInitialAngleGate: !policy.fullAutoKeepInitialAngleGate,
    });
  }

  $effect(() => {
    void projectId;
    void channelId;
    void scope;
    void loadPolicy();
  });
</script>

<div class="rpb" class:compact>
  <div class="rpb-row">
    <div class="rpb-modes" role="group" aria-label="Cadence de revue agent">
      <button
        type="button"
        class="rpb-btn"
        class:active={policy.mode === 'every_5min'}
        disabled={busy}
        onclick={() => selectMode('every_5min')}
      >
        5 min (défaut)
      </button>
      <button
        type="button"
        class="rpb-btn"
        class:active={policy.mode === 'custom_interval'}
        disabled={busy}
        onclick={() => selectMode('custom_interval')}
      >
        Personnalisé
      </button>
      <button
        type="button"
        class="rpb-btn"
        class:active={policy.mode === 'full_auto_end_review'}
        disabled={busy}
        onclick={() => selectMode('full_auto_end_review')}
      >
        Tout auto (revue fin)
      </button>
    </div>

    {#if policy.mode === 'custom_interval'}
      <label class="rpb-min">
        <span>Min</span>
        <input
          type="number"
          min="1"
          max="30"
          value={customMinutes}
          disabled={busy}
          onchange={onMinutesChange}
        />
      </label>
    {/if}

    <div class="rpb-modes" role="group" aria-label="Porte Storyboard (étape 11)">
      <span class="rpb-group-lbl">Storyboard :</span>
      <button
        type="button"
        class="rpb-btn"
        class:active={sbMode === 'off'}
        disabled={busy}
        title="Auto continu après Triple Auto-Audit sur planches PNG"
        onclick={() => selectStoryboardMode('off')}
      >
        ⚡ Auto
      </button>
      <button
        type="button"
        class="rpb-btn"
        class:active={sbMode === 'hook_only'}
        disabled={busy}
        title="Pause humaine uniquement sur le Hook 0–30 s"
        onclick={() => selectStoryboardMode('hook_only')}
      >
        ◎ Hook 30s
      </button>
      <button
        type="button"
        class="rpb-btn"
        class:active={sbMode === 'full_board'}
        disabled={busy}
        title="Pause humaine sur tout le storyboard avant le montage 30 fps"
        onclick={() => selectStoryboardMode('full_board')}
      >
        ✋ Pause totale
      </button>
    </div>

    <div class="rpb-modes" role="group" aria-label="Audit vidéo Hook 0–30 s (Vision)">
      <span class="rpb-group-lbl">Audit Hook 30s :</span>
      <button
        type="button"
        class="rpb-btn"
        class:active={hookMode === 'off'}
        disabled={busy}
        title="Désactive l'audit vidéo automatique du Hook 0–30 s"
        onclick={() => selectHookAuditMode('off')}
      >
        Désactivé
      </button>
      <button
        type="button"
        class="rpb-btn"
        class:active={hookMode === 'auto'}
        disabled={busy}
        title="Lance l'audit vidéo Hook 0–30 s en silencieux (non bloquant sans moteur)"
        onclick={() => selectHookAuditMode('auto')}
      >
        Auto
      </button>
      <button
        type="button"
        class="rpb-btn"
        class:active={hookMode === 'require'}
        disabled={busy}
        title="Exige un rapport Hook 0–30 s accepté lorsqu'un moteur Vision a répondu"
        onclick={() => selectHookAuditMode('require')}
      >
        Exigé
      </button>
    </div>

    {#if savedHint}
      <span class="rpb-saved">{savedHint}</span>
    {/if}
  </div>

  {#if policy.mode === 'full_auto_end_review' || scope === 'global'}
    <label class="rpb-toggle">
      <input
        type="checkbox"
        checked={policy.fullAutoKeepInitialAngleGate}
        disabled={busy}
        onchange={toggleInitialAngleGate}
      />
      <span>
        Valider l'angle au démarrage (Option 1 · défaut)
        {#if !policy.fullAutoKeepInitialAngleGate}
          — Option 2 : 100 % autonome dès le départ
        {/if}
      </span>
    </label>
  {/if}
</div>

<style>
  .rpb {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 12px;
    background: var(--bg-surface);
    border: 1px solid var(--separator);
    border-radius: 8px;
  }
  .rpb.compact {
    padding: 6px 8px;
  }
  .rpb-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .rpb-modes {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: var(--bg-app);
    padding: 2px;
    border-radius: 6px;
    border: 1px solid var(--separator);
  }
  .rpb-group-lbl {
    font-size: 11px;
    color: var(--text-muted);
    padding: 0 4px 0 6px;
  }
  .rpb-btn {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: 12px;
    padding: 4px 8px;
    border-radius: 4px;
    cursor: pointer;
  }
  .rpb-btn.active {
    background: var(--accent-soft);
    color: var(--text-primary);
    font-weight: 600;
  }
  .rpb-min {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--text-secondary);
  }
  .rpb-min input {
    width: 56px;
    padding: 2px 4px;
    background: var(--bg-app);
    color: var(--text-primary);
    border: 1px solid var(--separator);
    border-radius: 4px;
    font-size: 12px;
  }
  .rpb-saved {
    font-size: 11px;
    color: var(--accent);
  }
  .rpb-toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text-secondary);
    cursor: pointer;
  }
</style>
