<script lang="ts">
  let {
    value,
    min = -Infinity,
    max = Infinity,
    step = 1,
    precision,
    unit = '',
    label = '',
    defaultValue,
    disabled = false,
    ariaLabel,
    oninput,
    onchange,
  }: {
    value: number;
    min?: number;
    max?: number;
    step?: number;
    precision?: number;
    unit?: string;
    label?: string;
    defaultValue?: number;
    disabled?: boolean;
    ariaLabel?: string;
    oninput?: (next: number) => void;
    onchange?: (next: number) => void;
  } = $props();

  let editing = $state(false);
  let dragging = $state(false);
  let draft = $state('');
  let inputEl = $state<HTMLInputElement | null>(null);

  const decimals = $derived.by(() => {
    if (typeof precision === 'number') return Math.max(0, precision);
    const s = String(step);
    const dot = s.indexOf('.');
    return dot >= 0 ? Math.min(3, s.length - dot - 1) : 0;
  });

  function clampRound(raw: number): number {
    if (!Number.isFinite(raw)) return value;
    const clamped = Math.max(min, Math.min(max, raw));
    const factor = Math.pow(10, decimals);
    return Math.round(clamped * factor) / factor;
  }

  const formattedValue = $derived(
    Number.isFinite(value) ? (decimals > 0 ? value.toFixed(decimals) : String(Math.round(value))) : '0',
  );

  const canReset = $derived(
    !disabled &&
      defaultValue !== undefined &&
      Number.isFinite(defaultValue) &&
      Math.abs(value - defaultValue) > Math.max(1e-4, step * 0.05),
  );

  function emitLive(next: number): void {
    const clean = clampRound(next);
    if (oninput) oninput(clean);
    else onchange?.(clean);
  }

  function emitCommit(next: number): void {
    const clean = clampRound(next);
    if (onchange) onchange(clean);
    else oninput?.(clean);
  }

  function startEdit(): void {
    if (disabled) return;
    draft = formattedValue;
    editing = true;
    queueMicrotask(() => {
      inputEl?.focus();
      inputEl?.select();
    });
  }

  function commitEdit(): void {
    if (!editing) return;
    editing = false;
    const parsed = Number(draft.replace(',', '.').trim());
    if (Number.isFinite(parsed)) {
      emitCommit(parsed);
    }
  }

  function cancelEdit(): void {
    editing = false;
  }

  function handlePointerDown(e: PointerEvent): void {
    if (disabled || editing || e.button !== 0) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest('.scrub-reset-btn')) return;
    e.preventDefault();
    const startX = e.clientX;
    const origVal = Number.isFinite(value) ? value : 0;
    let moved = false;
    let latest = origVal;

    const onMove = (me: PointerEvent) => {
      const dx = me.clientX - startX;
      if (!moved && Math.abs(dx) < 3) return;
      moved = true;
      dragging = true;
      const mult = me.shiftKey ? 0.1 : me.altKey ? 5 : 1;
      const pxPerStep = 4;
      const deltaSteps = (dx / pxPerStep) * step * mult;
      latest = clampRound(origVal + deltaSteps);
      emitLive(latest);
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
      dragging = false;
      if (!moved) {
        startEdit();
      } else {
        emitCommit(latest);
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
  }

  function handleKeyDown(e: KeyboardEvent): void {
    if (disabled || editing) return;
    if (e.key === 'Enter' || e.key === 'F2') {
      e.preventDefault();
      startEdit();
      return;
    }
    if (e.key === 'ArrowUp' || e.key === 'ArrowRight') {
      e.preventDefault();
      const mult = e.shiftKey ? 10 : e.altKey ? 0.1 : 1;
      emitCommit(value + step * mult);
    } else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') {
      e.preventDefault();
      const mult = e.shiftKey ? 10 : e.altKey ? 0.1 : 1;
      emitCommit(value - step * mult);
    } else if ((e.key === 'Backspace' || e.key === 'Delete') && canReset && defaultValue !== undefined) {
      e.preventDefault();
      emitCommit(defaultValue);
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  class="scrub-num"
  class:is-disabled={disabled}
  class:is-dragging={dragging}
  class:is-editing={editing}
  role="spinbutton"
  tabindex={disabled ? -1 : 0}
  aria-label={ariaLabel || label || 'Valeur numérique'}
  aria-valuenow={value}
  aria-valuemin={Number.isFinite(min) ? min : undefined}
  aria-valuemax={Number.isFinite(max) ? max : undefined}
  aria-disabled={disabled}
  title={disabled ? undefined : 'Glisser horizontalement pour ajuster (Maj = fin) · Cliquer pour saisir'}
  onpointerdown={handlePointerDown}
  onkeydown={handleKeyDown}
>
  {#if label}
    <span class="scrub-label">{label}</span>
  {/if}
  {#if editing}
    <input
      bind:this={inputEl}
      type="text"
      inputmode="decimal"
      class="scrub-input mono"
      bind:value={draft}
      onkeydown={(e) => {
        if (e.key === 'Enter') {
          e.preventDefault();
          commitEdit();
        } else if (e.key === 'Escape') {
          e.preventDefault();
          cancelEdit();
        }
      }}
      onblur={commitEdit}
    />
  {:else}
    <span class="scrub-val mono">{formattedValue}{#if unit}<span class="scrub-unit">{unit}</span>{/if}</span>
  {/if}
  {#if canReset && !editing && defaultValue !== undefined}
    <button
      type="button"
      class="scrub-reset-btn"
      title={`Réinitialiser (${defaultValue}${unit})`}
      aria-label={`Réinitialiser ${label || 'la valeur'}`}
      onclick={(e) => {
        e.stopPropagation();
        emitCommit(defaultValue);
      }}
    >
      ↺
    </button>
  {/if}
</div>

<style>
  .scrub-num {
    position: relative;
    height: 26px;
    min-width: 0;
    padding: 0 7px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-app);
    color: var(--text-primary);
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
    gap: 5px;
    cursor: ew-resize;
    user-select: none;
    transition: border-color 120ms ease, background 120ms ease;
    width: 100%;
  }
  .scrub-num:hover:not(.is-disabled) {
    border-color: var(--border-strong);
    background: var(--bg-surface);
  }
  .scrub-num:focus-visible,
  .scrub-num.is-dragging,
  .scrub-num.is-editing {
    outline: none;
    border-color: var(--accent-stroke);
    background: var(--bg-surface);
  }
  .scrub-num.is-disabled {
    opacity: 0.48;
    cursor: not-allowed;
  }
  .scrub-label {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--text-muted);
    flex-shrink: 0;
    white-space: nowrap;
  }
  .scrub-val {
    font-size: 11.5px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--text-primary);
    margin-left: auto;
    white-space: nowrap;
  }
  .scrub-unit {
    margin-left: 2px;
    font-size: 10px;
    font-weight: 500;
    color: var(--text-muted);
  }
  .scrub-input {
    width: 100%;
    min-width: 0;
    height: 100%;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
    text-align: right;
    outline: none;
    padding: 0;
  }
  .scrub-reset-btn {
    width: 16px;
    height: 16px;
    border: none;
    border-radius: 4px;
    background: var(--bg-surface-hover);
    color: var(--text-secondary);
    font-size: 10px;
    line-height: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    opacity: 0;
    padding: 0;
    transition: opacity 110ms ease, color 110ms ease;
  }
  .scrub-num:hover .scrub-reset-btn,
  .scrub-num:focus-within .scrub-reset-btn {
    opacity: 1;
  }
  .scrub-reset-btn:hover {
    color: var(--accent);
  }
</style>
