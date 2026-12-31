export interface TooltipInput {
  label: string;
  shortcut?: string;
  detail?: string;
}

export type TooltipParam = string | TooltipInput | null | undefined;

interface NormalizedTooltip {
  label: string;
  shortcut?: string;
  detail?: string;
}

let tooltipEl: HTMLDivElement | null = null;
let activeHost: HTMLElement | null = null;
let showTimer: ReturnType<typeof setTimeout> | null = null;
let globalListenersAttached = false;
let mountedTooltipCount = 0;

function normalize(param: TooltipParam): NormalizedTooltip | null {
  if (!param) return null;
  if (typeof param === 'string') {
    const label = param.trim();
    return label ? { label } : null;
  }
  const label = param.label?.trim();
  if (!label) return null;
  return {
    label,
    shortcut: param.shortcut?.trim() || undefined,
    detail: param.detail?.trim() || undefined,
  };
}

function ensureTooltipEl(): HTMLDivElement {
  if (!tooltipEl) {
    const el = document.createElement('div');
    el.className = 'tc-tooltip';
    el.setAttribute('role', 'tooltip');
    document.body.appendChild(el);
    tooltipEl = el;
  }
  return tooltipEl;
}

function clearShowTimer(): void {
  if (showTimer !== null) {
    clearTimeout(showTimer);
    showTimer = null;
  }
}

function hideTooltip(): void {
  clearShowTimer();
  activeHost = null;
  if (tooltipEl) {
    tooltipEl.classList.remove('is-visible');
  }
}

function onGlobalTooltipKeydown(e: KeyboardEvent): void {
  if (e.key === 'Escape') hideTooltip();
}

function attachGlobalListeners(): void {
  if (globalListenersAttached || typeof window === 'undefined') return;
  globalListenersAttached = true;
  window.addEventListener('scroll', hideTooltip, { capture: true, passive: true });
  window.addEventListener('blur', hideTooltip);
  window.addEventListener('keydown', onGlobalTooltipKeydown);
}

/** Détache les listeners globaux du système d'infobulles lorsque plus aucun hôte n'est monté. */
export function disposeTooltipGlobalListeners(): void {
  hideTooltip();
  if (!globalListenersAttached || typeof window === 'undefined') return;
  window.removeEventListener('scroll', hideTooltip, { capture: true });
  window.removeEventListener('blur', hideTooltip);
  window.removeEventListener('keydown', onGlobalTooltipKeydown);
  globalListenersAttached = false;
}

function renderContent(el: HTMLDivElement, data: NormalizedTooltip): void {
  el.textContent = '';
  const head = document.createElement('div');
  head.className = 'tc-tooltip-head';

  const labelSpan = document.createElement('span');
  labelSpan.className = 'tc-tooltip-label';
  labelSpan.textContent = data.label;
  head.appendChild(labelSpan);

  if (data.shortcut) {
    const kbd = document.createElement('kbd');
    kbd.className = 'tc-tooltip-kbd';
    kbd.textContent = data.shortcut;
    head.appendChild(kbd);
  }

  el.appendChild(head);

  if (data.detail) {
    const detail = document.createElement('div');
    detail.className = 'tc-tooltip-detail';
    detail.textContent = data.detail;
    el.appendChild(detail);
  }
}

function positionTooltip(el: HTMLDivElement, host: HTMLElement): void {
  el.style.left = '0px';
  el.style.top = '0px';
  const rect = host.getBoundingClientRect();
  const tipRect = el.getBoundingClientRect();

  let top = rect.top - tipRect.height - 7;
  if (top < 8) {
    top = rect.bottom + 7;
  }

  const rawLeft = rect.left + rect.width / 2 - tipRect.width / 2;
  const maxLeft = Math.max(8, window.innerWidth - tipRect.width - 8);
  const left = Math.max(8, Math.min(maxLeft, rawLeft));

  el.style.top = `${Math.round(top)}px`;
  el.style.left = `${Math.round(left)}px`;
}

function showForHost(host: HTMLElement, data: NormalizedTooltip): void {
  if (!host.isConnected) return;
  const el = ensureTooltipEl();
  activeHost = host;
  renderContent(el, data);
  positionTooltip(el, host);
  el.classList.add('is-visible');
}

export function tooltip(
  node: HTMLElement,
  initial: TooltipParam,
): { update(next: TooltipParam): void; destroy(): void } {
  mountedTooltipCount += 1;
  attachGlobalListeners();

  let current = normalize(initial);

  function syncAria(): void {
    if (node.hasAttribute('title')) {
      node.removeAttribute('title');
    }
    if (current) {
      const aria = current.shortcut ? `${current.label} (${current.shortcut})` : current.label;
      node.setAttribute('aria-label', aria);
    }
  }

  syncAria();

  function onPointerEnter(): void {
    if (!current) return;
    clearShowTimer();
    showTimer = setTimeout(() => {
      showTimer = null;
      if (current) showForHost(node, current);
    }, 160);
  }

  function onFocusIn(): void {
    if (!current) return;
    if (node.matches(':focus-visible')) {
      clearShowTimer();
      showForHost(node, current);
    }
  }

  function onHide(): void {
    if (activeHost === node) {
      hideTooltip();
    } else {
      clearShowTimer();
    }
  }

  node.addEventListener('pointerenter', onPointerEnter);
  node.addEventListener('pointerleave', onHide);
  node.addEventListener('pointerdown', onHide);
  node.addEventListener('click', onHide);
  node.addEventListener('focusin', onFocusIn);
  node.addEventListener('focusout', onHide);

  return {
    update(next: TooltipParam): void {
      current = normalize(next);
      syncAria();
      if (activeHost === node) {
        if (current) {
          showForHost(node, current);
        } else {
          hideTooltip();
        }
      }
    },
    destroy(): void {
      node.removeEventListener('pointerenter', onPointerEnter);
      node.removeEventListener('pointerleave', onHide);
      node.removeEventListener('pointerdown', onHide);
      node.removeEventListener('click', onHide);
      node.removeEventListener('focusin', onFocusIn);
      node.removeEventListener('focusout', onHide);
      if (activeHost === node) {
        hideTooltip();
      } else {
        clearShowTimer();
      }
      mountedTooltipCount = Math.max(0, mountedTooltipCount - 1);
      if (mountedTooltipCount === 0) {
        disposeTooltipGlobalListeners();
      }
    },
  };
}
