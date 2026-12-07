import type { Action } from 'svelte/action';

/**
 * Resolves a CSS grid-template-columns value so that compact (single-pane)
 * layouts never collapse the active pane into a 3-column track.
 */
export function resolveGridTemplate(
  compact: boolean,
  stacked: boolean,
  columns: string,
): string {
  if (compact && !stacked) {
    return 'minmax(0, 1fr)';
  }
  return columns;
}

export type DragResizeDirection = 'left' | 'right' | 'top' | 'bottom';

export interface DragResizeOptions {
  direction: DragResizeDirection;
  value: number;
  min: number;
  max: number;
  onChange: (nextValue: number) => void;
  onEnd?: (finalValue: number) => void;
}

/**
 * Svelte action for pointer-captured splitter resizing without sign inversion
 * or leaked window event listeners.
 */
export const dragResize: Action<HTMLElement, DragResizeOptions> = (node, initialOptions) => {
  let options = initialOptions;

  function onPointerDown(event: PointerEvent) {
    if (event.button !== 0) return;
    event.preventDefault();
    const target = event.currentTarget as HTMLElement;
    target.setPointerCapture(event.pointerId);

    const startPos =
      options.direction === 'left' || options.direction === 'right'
        ? event.clientX
        : event.clientY;
    const startValue = options.value;
    let latestValue = startValue;

    function computeNext(clientPos: number): number {
      const delta = clientPos - startPos;
      let raw = startValue;
      switch (options.direction) {
        case 'right':
        case 'bottom':
          raw = startValue + delta;
          break;
        case 'left':
        case 'top':
          raw = startValue - delta;
          break;
      }
      return Math.max(options.min, Math.min(options.max, Math.round(raw)));
    }

    function onPointerMove(moveEvent: PointerEvent) {
      const pos =
        options.direction === 'left' || options.direction === 'right'
          ? moveEvent.clientX
          : moveEvent.clientY;
      latestValue = computeNext(pos);
      options.onChange(latestValue);
    }

    function onPointerUp(upEvent: PointerEvent) {
      target.releasePointerCapture(upEvent.pointerId);
      target.removeEventListener('pointermove', onPointerMove);
      target.removeEventListener('pointerup', onPointerUp);
      target.removeEventListener('pointercancel', onPointerUp);
      options.onEnd?.(latestValue);
    }

    target.addEventListener('pointermove', onPointerMove);
    target.addEventListener('pointerup', onPointerUp);
    target.addEventListener('pointercancel', onPointerUp);
  }

  node.addEventListener('pointerdown', onPointerDown);

  return {
    update(newOptions: DragResizeOptions) {
      options = newOptions;
    },
    destroy() {
      node.removeEventListener('pointerdown', onPointerDown);
    },
  };
};

export interface FloatingClampOptions {
  x: number;
  y: number;
  anchorTop?: number;
  anchorBottom?: number;
  anchorLeft?: number;
  anchorRight?: number;
  align?: 'start' | 'end';
  flipSide?: boolean;
  margin?: number;
  gap?: number;
}

/**
 * Computes viewport-clamped `left` and `top` coordinates for a fixed floating
 * surface (popover, context menu, submenu) from its measured dimensions.
 */
export function computeClampedFloatingPosition(
  width: number,
  height: number,
  viewportWidth: number,
  viewportHeight: number,
  options: FloatingClampOptions,
): { left: number; top: number } {
  const margin = options.margin ?? 8;
  const gap = options.gap ?? 6;
  const maxLeft = Math.max(margin, viewportWidth - width - margin);
  const maxTop = Math.max(margin, viewportHeight - height - margin);

  let desiredLeft = options.x;
  if (options.align === 'end' && options.anchorRight !== undefined) {
    desiredLeft = options.anchorRight - width;
  } else if (options.flipSide && options.anchorLeft !== undefined && desiredLeft + width > viewportWidth - margin) {
    const flippedLeft = options.anchorLeft - width + 2;
    if (flippedLeft >= margin) {
      desiredLeft = flippedLeft;
    }
  }

  let desiredTop = options.y;
  if (desiredTop + height > viewportHeight - margin && options.anchorTop !== undefined) {
    const aboveTop = options.anchorTop - gap - height;
    if (aboveTop >= margin) {
      desiredTop = aboveTop;
    }
  }

  return {
    left: Math.round(Math.max(margin, Math.min(desiredLeft, maxLeft))),
    top: Math.round(Math.max(margin, Math.min(desiredTop, maxTop))),
  };
}

/**
 * Svelte action that moves a floating element (popover, backdrop) to `document.body`
 * so `position: fixed` is never trapped by ancestor `container-type` or `transform`.
 */
export const portalToBody: Action<HTMLElement> = (node) => {
  if (typeof document !== 'undefined' && node.parentNode !== document.body) {
    document.body.appendChild(node);
  }
  return {
    destroy() {
      node.remove();
    },
  };
};

/**
 * Svelte action that keeps a `position: fixed` floating element inside the
 * visible viewport using its real rendered dimensions.
 */
export const clampToViewport: Action<HTMLElement, FloatingClampOptions> = (node, initialOptions) => {
  let options = initialOptions;

  function apply() {
    const pos = computeClampedFloatingPosition(
      node.offsetWidth,
      node.offsetHeight,
      window.innerWidth,
      window.innerHeight,
      options,
    );
    node.style.left = `${pos.left}px`;
    node.style.top = `${pos.top}px`;
    node.style.right = 'auto';
  }

  apply();
  const resizeObserver = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(apply) : null;
  resizeObserver?.observe(node);
  window.addEventListener('resize', apply);

  return {
    update(newOptions: FloatingClampOptions) {
      options = newOptions;
      apply();
    },
    destroy() {
      resizeObserver?.disconnect();
      window.removeEventListener('resize', apply);
    },
  };
};
