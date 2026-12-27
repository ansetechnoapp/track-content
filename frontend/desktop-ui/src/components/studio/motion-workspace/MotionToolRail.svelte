<script lang="ts">
  import Icon from '../../Icon.svelte';
  import { studio } from '../../../lib/studio.svelte';
  import { clampToViewport, portalToBody } from '../../../lib/layoutGuards';
  import { tooltip } from '../../../lib/tooltip';
  import {
    motionWorkspace,
    type MotionShapePreset,
    type MotionToolId,
  } from '../../../lib/motionWorkspace.svelte';

  let shapeMenuOpen = $state(false);
  let shapeAnchor = $state<{ x: number; y: number } | null>(null);

  const TOOLS: Array<{ id: MotionToolId; icon: string; label: string }> = [
    { id: 'select', icon: 'cursor', label: 'Sélection & Transformation (Alt+1)' },
    { id: 'node', icon: 'node', label: 'Sélection directe (Alt+2)' },
    { id: 'anchor', icon: 'anchor', label: 'Centrer le point d’ancrage (Alt+3)' },
    { id: 'shape', icon: 'shapes', label: 'Forme vectorielle (U / Alt+4)' },
    { id: 'pen', icon: 'pen', label: 'Tracé vectoriel (Alt+5)' },
    { id: 'text', icon: 'text', label: 'Texte direct sur le canevas (T / Alt+6)' },
    { id: 'mask', icon: 'mask', label: 'Masque de calque (G / Alt+7)' },
    { id: 'hand', icon: 'hand', label: 'Main / Déplacer la vue (Alt+8)' },
  ];

  const SHAPE_PRESETS: Array<{ id: MotionShapePreset; label: string }> = [
    { id: 'rect', label: 'Rectangle' },
    { id: 'rounded_rect', label: 'Arrondi' },
    { id: 'circle', label: 'Cercle' },
    { id: 'line', label: 'Ligne' },
    { id: 'arrow', label: 'Flèche' },
    { id: 'viewfinder', label: 'Viseur' },
    { id: 'path_wave', label: 'Courbe SVG' },
  ];

  function selectTool(id: MotionToolId): void {
    motionWorkspace.activeTool = id;
    if (id !== 'shape') {
      shapeMenuOpen = false;
    }
    if (id === 'anchor' && studio.selectedClipId) {
      void motionWorkspace.alignSelectedClips('center_h');
      void motionWorkspace.alignSelectedClips('center_v');
    }
  }
</script>

<aside class="motion-tool-rail" aria-label="Outils Motion & Vector">
  <div class="motion-rail-group">
    {#each TOOLS as tool (tool.id)}
      <div class="motion-rail-item">
        <button
          type="button"
          class="motion-rail-btn"
          class:active={motionWorkspace.activeTool === tool.id}
          use:tooltip={tool.label}
          onclick={(e) => {
            if (tool.id === 'shape' && motionWorkspace.activeTool === 'shape') {
              const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
              shapeAnchor = { x: r.right + 6, y: r.top };
              shapeMenuOpen = !shapeMenuOpen;
            } else {
              selectTool(tool.id);
            }
          }}
        >
          <Icon name={tool.icon} size={15} />
        </button>
      </div>
    {/each}
  </div>

  <div class="motion-rail-sep"></div>

  <button
    type="button"
    class="motion-rail-btn"
    class:active={motionWorkspace.wireframeMode}
    use:tooltip={'Mode Fil de fer (Alt+W)'}
    onclick={() => (motionWorkspace.wireframeMode = !motionWorkspace.wireframeMode)}
  >
    <Icon name="wireframe" size={15} />
  </button>

  <div class="motion-rail-spacer"></div>

  <div class="motion-rail-group">
    <button
      type="button"
      class="motion-rail-btn"
      class:active={motionWorkspace.leftDrawerTab === 'Médias'}
      use:tooltip={'Médias du projet'}
      onclick={() => motionWorkspace.toggleLeftDrawer('Médias')}
    >
      <Icon name="media" size={15} />
    </button>
    <button
      type="button"
      class="motion-rail-btn"
      class:active={motionWorkspace.leftDrawerTab === 'Template'}
      use:tooltip={'Templates & Gabarits'}
      onclick={() => motionWorkspace.toggleLeftDrawer('Template')}
    >
      <Icon name="template" size={15} />
    </button>
    <button
      type="button"
      class="motion-rail-btn"
      class:active={motionWorkspace.leftDrawerTab === 'Effects'}
      use:tooltip={'Effets vidéo'}
      onclick={() => motionWorkspace.toggleLeftDrawer('Effects')}
    >
      <Icon name="sparkles" size={15} />
    </button>
    <button
      type="button"
      class="motion-rail-btn"
      class:active={motionWorkspace.leftDrawerTab === 'Séquences'}
      use:tooltip={'Séquences & Calques'}
      onclick={() => motionWorkspace.toggleLeftDrawer('Séquences')}
    >
      <Icon name="layers" size={15} />
    </button>
  </div>
</aside>

{#if shapeMenuOpen && shapeAnchor}
  <div use:portalToBody>
    <button
      type="button"
      class="popover-backdrop"
      aria-label="Fermer les formes"
      onclick={() => (shapeMenuOpen = false)}
    ></button>
    <div
      class="motion-shape-popover"
      role="menu"
      style={`left:${shapeAnchor.x}px; top:${shapeAnchor.y}px;`}
      use:clampToViewport={{ x: shapeAnchor.x, y: shapeAnchor.y }}
    >
      {#each SHAPE_PRESETS as preset (preset.id)}
        <button
          type="button"
          class="motion-shape-option"
          class:active={motionWorkspace.shapePreset === preset.id}
          onclick={() => {
            motionWorkspace.shapePreset = preset.id;
            motionWorkspace.activeTool = 'shape';
            shapeMenuOpen = false;
          }}
        >
          {preset.label}
        </button>
      {/each}
    </div>
  </div>
{/if}
