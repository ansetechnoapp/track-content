<script lang="ts">
  import Icon from '../Icon.svelte';
  import PlannerStepCard from './PlannerStepCard.svelte';
  import { computeCanvasLayout } from './plannerCanvasLayout';
  import { activePlanner, NICHE_CORE_ID } from '../../lib/activePlanner.svelte';

  let { inspectorOpen = false }: { inspectorOpen?: boolean } = $props();

  let stageEl: HTMLElement | null = $state(null);
  let viewWidth = $state(0);
  let viewHeight = $state(0);
  let panX = $state(-88);
  let panY = $state(-60);
  let zoom = $state(1);
  let dragging = $state(false);
  let animated = $state(false);
  let hasInitialFit = $state(false);
  let dragOrigin = { x: 0, y: 0, panX: 0, panY: 0 };
  let animationTimer: ReturnType<typeof setTimeout> | null = null;
  let lastFocusSeq = 0;
  let lastActiveId: string | null = null;

  const layout = $derived(
    computeCanvasLayout(
      activePlanner.creators,
      activePlanner.steps,
      activePlanner.activeStep?.stepId ?? null,
    ),
  );
  const zoomPct = $derived(Math.round(zoom * 100));
  const styleTitle = $derived(activePlanner.forgeStyle?.title || 'Style de niche');

  function clampZoom(value: number): number {
    return Math.min(1.65, Math.max(0.35, value));
  }

  function smooth(): void {
    animated = true;
    if (animationTimer !== null) clearTimeout(animationTimer);
    animationTimer = setTimeout(() => {
      animationTimer = null;
      animated = false;
    }, 380);
  }

  function fitAll(): void {
    if (!viewWidth || !viewHeight) return;
    const topHud = stageEl?.querySelector('.pc-top') as HTMLElement | null;
    const topMargin = Math.max(112, topHud ? topHud.getBoundingClientRect().height + 24 : 112);
    const availableHeight = Math.max(120, viewHeight - topMargin - 24);
    const nextZoom = clampZoom(
      Math.min(viewWidth / (layout.width + 160), availableHeight / layout.height),
    );
    smooth();
    zoom = nextZoom;
    panX = (viewWidth - layout.width * nextZoom) / 2;
    panY = Math.max(topMargin, topMargin + (availableHeight - layout.height * nextZoom) / 2);
  }

  function centerOn(x: number, y: number, nextZoom = zoom): void {
    smooth();
    zoom = clampZoom(nextZoom);
    panX = viewWidth / 2 - x * zoom;
    panY = viewHeight / 2 - y * zoom;
  }

  function focusNode(stepId: string | null): void {
    if (!viewWidth || !viewHeight) return;
    if (stepId === NICHE_CORE_ID) {
      centerOn(layout.coreNode.x + layout.coreNode.w / 2, layout.coreNode.y, 0.9);
      return;
    }
    const node = layout.stepNodes.find((entry) => entry.step.stepId === stepId);
    if (!node) {
      fitAll();
      return;
    }
    centerOn(node.x + node.w / 2, node.y + node.h / 2, Math.max(zoom, 0.85));
  }

  function focusActive(): void {
    focusNode(activePlanner.activeStep?.stepId ?? activePlanner.selectedNodeId);
  }

  function onPointerDown(event: PointerEvent): void {
    if (event.button === 2) return;
    const target = event.target as HTMLElement | null;
    if (target?.closest('.pc-card, .pc-hud, .pc-minimap, button')) return;
    dragging = true;
    animated = false;
    activePlanner.followAgent = false;
    dragOrigin = { x: event.clientX, y: event.clientY, panX, panY };
    stageEl?.setPointerCapture(event.pointerId);
  }

  function onPointerMove(event: PointerEvent): void {
    if (!dragging) return;
    panX = dragOrigin.panX + (event.clientX - dragOrigin.x);
    panY = dragOrigin.panY + (event.clientY - dragOrigin.y);
  }

  function onPointerUp(): void {
    dragging = false;
  }

  function onWheel(event: WheelEvent): void {
    event.preventDefault();
    if (!stageEl) return;
    const rect = stageEl.getBoundingClientRect();
    const pointerX = event.clientX - rect.left;
    const pointerY = event.clientY - rect.top;
    const factor = event.deltaY < 0 ? 1.12 : 1 / 1.12;
    const nextZoom = clampZoom(zoom * factor);
    const worldX = (pointerX - panX) / zoom;
    const worldY = (pointerY - panY) / zoom;
    animated = false;
    zoom = nextZoom;
    panX = pointerX - worldX * nextZoom;
    panY = pointerY - worldY * nextZoom;
  }

  function zoomBy(factor: number): void {
    const nextZoom = clampZoom(zoom * factor);
    centerOn(
      (viewWidth / 2 - panX) / zoom,
      (viewHeight / 2 - panY) / zoom,
      nextZoom,
    );
  }

  function resetZoom(): void {
    centerOn(
      (viewWidth / 2 - panX) / zoom,
      (viewHeight / 2 - panY) / zoom,
      1,
    );
  }

  function onMiniClick(event: MouseEvent): void {
    const target = event.currentTarget as SVGSVGElement;
    const rect = target.getBoundingClientRect();
    const worldX = ((event.clientX - rect.left) / rect.width) * layout.width;
    const worldY = ((event.clientY - rect.top) / rect.height) * layout.height;
    activePlanner.followAgent = false;
    centerOn(worldX, worldY);
  }

  function statusClass(status: string): string {
    if (status === 'done' || status === 'skipped') return 'done';
    if (status === 'waiting_human') return 'waiting';
    if (status === 'active') return 'active';
    return 'pending';
  }

  $effect(() => {
    if (!hasInitialFit && viewWidth > 0 && viewHeight > 0) {
      hasInitialFit = true;
      lastActiveId = activePlanner.activeStep?.stepId ?? null;
      fitAll();
    }
  });

  $effect(() => {
    const seq = activePlanner.focusRequestSeq;
    const follow = activePlanner.followAgent;
    const activeId = activePlanner.activeStep?.stepId ?? null;
    const selectedId = activePlanner.selectedNodeId;
    if (!hasInitialFit) return;
    if (seq !== lastFocusSeq) {
      lastFocusSeq = seq;
      lastActiveId = activeId;
      focusNode(follow ? activeId : selectedId);
      return;
    }
    if (follow && activeId !== lastActiveId) {
      lastActiveId = activeId;
      focusNode(activeId);
    }
  });
</script>

<div
  class="pc-stage"
  class:is-dragging={dragging}
  class:inspector-open={inspectorOpen}
  bind:this={stageEl}
  bind:clientWidth={viewWidth}
  bind:clientHeight={viewHeight}
  style="--pc-grid-size:{28 * zoom}px; --pc-grid-x:{panX}px; --pc-grid-y:{panY}px;"
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
  onpointercancel={onPointerUp}
  onwheel={onWheel}
  role="application"
  aria-label="Toile de planification pan et zoom"
>
  <div
    class="pc-world"
    class:animated
    style="transform: translate3d({panX}px, {panY}px, 0) scale({zoom}); width:{layout.width}px; height:{layout.height}px;"
  >
    <svg class="pc-edges" width={layout.width} height={layout.height} aria-hidden="true">
      {#each layout.creatorNodes as creatorNode (creatorNode.id)}
        <path
          class="pc-edge future"
          d="M {creatorNode.x + creatorNode.w / 2} {creatorNode.y + creatorNode.h} C {creatorNode.x + creatorNode.w / 2} {creatorNode.y + creatorNode.h + 40}, {layout.coreNode.x + layout.coreNode.w / 2} {layout.coreNode.y - 40}, {layout.coreNode.x + layout.coreNode.w / 2} {layout.coreNode.y}"
        />
      {/each}
      {#each layout.edges as edge (edge.id)}
        <path class="pc-edge {edge.state}" d={edge.path} />
      {/each}
      {#if layout.skillFlowEdge}
        <path class="pc-edge skill-flow" d={layout.skillFlowEdge.path} />
      {/if}
    </svg>

    <div
      class="pc-core"
      class:selected={activePlanner.selectedNodeId === NICHE_CORE_ID}
      style="left:{layout.coreNode.x}px; top:{layout.coreNode.y}px; width:{layout.coreNode.w}px; height:{layout.coreNode.h}px;"
      role="button"
      tabindex="0"
      aria-label="Noyau Style et Skills de la niche"
      onclick={() => activePlanner.selectNode(NICHE_CORE_ID)}
      onkeydown={(event) => {
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          activePlanner.selectNode(NICHE_CORE_ID);
        }
      }}
    >
      <span class="pc-core-eyebrow"><Icon name="sparkles" size={11} /> Noyau de niche</span>
      <span class="pc-core-title">{styleTitle}</span>
      <span class="pc-core-sub">
        {activePlanner.creators.length} créateur(s) · {activePlanner.forgeSkills.length} chaîne · {activePlanner.projectSkills.length} projet
      </span>
    </div>

    {#each layout.creatorNodes as creatorNode (creatorNode.id)}
      <div
        class="pc-creator"
        style="left:{creatorNode.x}px; top:{creatorNode.y}px; width:{creatorNode.w}px; height:{creatorNode.h}px;"
      >
        {#if creatorNode.creator.avatarUrl}
          <img src={creatorNode.creator.avatarUrl} alt="" class="pc-creator-avatar" loading="lazy" />
        {:else}
          <span class="pc-creator-avatar fallback">{creatorNode.creator.title.slice(0, 1)}</span>
        {/if}
        <span class="pc-creator-name">{creatorNode.creator.title}</span>
      </div>
    {/each}

    {#each layout.phaseGroups as group (group.phase)}
      <div
        class="pc-island"
        style="left:{group.x}px; top:{group.y}px; width:{group.w}px; height:{group.h}px;"
      >
        <div class="pc-island-head">
          <Icon name={group.icon} size={12} />
          <span>{group.label}</span>
          <span class="pc-chip">{group.stepIds.length}</span>
        </div>
      </div>
    {/each}

    {#each layout.stepNodes as node (node.step.stepId)}
      <div
        class="pc-node"
        style="left:{node.x}px; top:{node.y}px; width:{node.w}px; height:{node.h}px;"
      >
        <PlannerStepCard
          step={node.step}
          selected={activePlanner.selectedNodeId === node.step.stepId}
          onselect={(stepId) => activePlanner.selectNode(stepId)}
        />
      </div>
    {/each}
  </div>

  <div class="pc-hud" role="group" aria-label="Contrôles de la toile">
    <button type="button" class="pc-hud-btn" title="Zoom arrière" onclick={() => zoomBy(1 / 1.18)}>
      <Icon name="zoomOut" size={13} />
    </button>
    <button type="button" class="pc-hud-btn pct" title="Zoom 100 %" onclick={resetZoom}>
      {zoomPct} %
    </button>
    <button type="button" class="pc-hud-btn" title="Zoom avant" onclick={() => zoomBy(1.18)}>
      <Icon name="zoomIn" size={13} />
    </button>
    <button type="button" class="pc-hud-btn" title="Tout cadrer" onclick={fitAll}>
      <Icon name="fit" size={13} />
    </button>
    <button
      type="button"
      class="pc-hud-pill"
      class:active={activePlanner.followAgent}
      title="Suivre l'agent"
      onclick={() => activePlanner.recenterOnAgent()}
    >
      ◎ Suivre l’agent
    </button>
  </div>

  <div
    class="pc-minimap"
    role="button"
    tabindex="0"
    aria-label="Mini-carte, cliquer pour recentrer"
    onclick={onMiniClick}
    onkeydown={(event) => {
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        focusActive();
      }
    }}
  >
    <svg width="176" height="104" viewBox="0 0 {layout.width} {layout.height}" preserveAspectRatio="xMidYMid meet">
      {#each layout.phaseGroups as group (group.phase)}
        <rect
          class="pc-mini-island"
          x={group.x}
          y={group.y}
          width={group.w}
          height={group.h}
          rx="10"
        />
      {/each}
      {#each layout.stepNodes as node (node.step.stepId)}
        <circle
          class="pc-mini-dot {statusClass(node.step.status)}"
          cx={node.x + node.w / 2}
          cy={node.y + node.h / 2}
          r="14"
        />
      {/each}
      <rect
        class="pc-mini-viewport"
        x={-panX / zoom}
        y={-panY / zoom}
        width={viewWidth / zoom}
        height={viewHeight / zoom}
        rx="8"
      />
    </svg>
  </div>
</div>
