<script lang="ts">
  import { app } from '../../../lib/state.svelte';
  import { bridge } from '../../../lib/ipc';
  import { createDragEntity, sendEntityToChat } from '../../../lib/dragEntity';
  import { clampToViewport, portalToBody } from '../../../lib/layoutGuards';
  import { studio } from '../../../lib/studio.svelte';
  import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
  import { isMotionCraftHaystack, motionCraftLive } from '../../../lib/studio/motionCraftLive.svelte';
  import {
    formatRulerLabel,
    type CtxMenuState,
    type RenameModalState,
  } from './timelineHelpers';

  let {
    ctxMenu = $bindable<CtxMenuState>(null),
    disabledSet,
    mutedSourceSet,
    linkedClipIds,
    onRename,
    onMarkWorkAreaOnSelectedClip,
  }: {
    ctxMenu: CtxMenuState;
    disabledSet: Set<string>;
    mutedSourceSet: Set<string>;
    linkedClipIds: Set<string>;
    onRename: (next: RenameModalState) => void;
    onMarkWorkAreaOnSelectedClip: () => void;
  } = $props();

  const comp = $derived(studio.activeComp);

  let transferSubOpen = $state(false);
  let transferAnchor = $state<{ left: number; right: number; top: number } | null>(null);
  let closeSubTimer: ReturnType<typeof setTimeout> | null = null;

  function cancelCloseSubmenu(): void {
    if (closeSubTimer) {
      clearTimeout(closeSubTimer);
      closeSubTimer = null;
    }
  }

  function scheduleCloseSubmenu(): void {
    cancelCloseSubmenu();
    closeSubTimer = setTimeout(() => {
      transferSubOpen = false;
    }, 140);
  }

  function openTransferSubmenu(anchor: HTMLElement): void {
    cancelCloseSubmenu();
    const rect = anchor.getBoundingClientRect();
    transferAnchor = { left: rect.left, right: rect.right, top: rect.top };
    transferSubOpen = true;
  }

  $effect(() => {
    if (!ctxMenu || ctxMenu.kind !== 'track') {
      cancelCloseSubmenu();
      transferSubOpen = false;
      transferAnchor = null;
    }
  });

  function rotateClipBy(clipId: string, deltaDeg: number): void {
    const current = studio.evaluateProperty(clipId, 'RotationDegrees', 0);
    const next = ((current + deltaDeg) % 360 + 360) % 360;
    void studio.updateClipExtended(clipId, {
      setKeyframe: {
        property: 'RotationDegrees',
        frame: 0,
        value: next,
        interpolation: 'Linear',
      },
    });
  }
</script>

{#if ctxMenu}
  {#key `${ctxMenu.kind}:${ctxMenu.x}:${ctxMenu.y}`}
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div
      class="tl-ctx-menu"
      style="left:{ctxMenu.x}px; top:{ctxMenu.y}px; max-height:calc(100vh - 16px); overflow-y:auto;"
      use:portalToBody
      use:clampToViewport={{ x: ctxMenu.x, y: ctxMenu.y, anchorTop: ctxMenu.y }}
      onclick={(e) => e.stopPropagation()}
    >
      {#if ctxMenu.kind === 'chrono'}
        {@const currentChrono = studio.compositions.find((c) => ctxMenu?.kind === 'chrono' && c.composition_id === ctxMenu.compositionId)}
        <div class="tl-ctx-title">{currentChrono?.name ?? 'Chronologie'}</div>
        <button
          class="tl-ctx-item"
          onclick={() => {
            if (ctxMenu?.kind === 'chrono' && currentChrono) {
              onRename({
                kind: 'chrono',
                id: currentChrono.composition_id,
                currentName: currentChrono.name,
                draft: currentChrono.name,
              });
            }
            ctxMenu = null;
          }}
        >
          <span>Renommer…</span>
        </button>
        <button
          class="tl-ctx-item"
          onclick={() => {
            if (ctxMenu?.kind === 'chrono') void studio.duplicateChronology(ctxMenu.compositionId);
            ctxMenu = null;
          }}
        >
          <span>Dupliquer la chronologie</span>
        </button>
        <button
          class="tl-ctx-item"
          disabled={ctxMenu.index === 0}
          onclick={() => {
            if (ctxMenu?.kind === 'chrono') void studio.pinChronology(ctxMenu.compositionId);
            ctxMenu = null;
          }}
        >
          <span>Définir comme chronologie principale</span>
        </button>
        <div class="tl-ctx-sep"></div>
        <button
          class="tl-ctx-item danger"
          disabled={studio.compositions.length <= 1}
          onclick={() => {
            if (ctxMenu?.kind === 'chrono') void studio.deleteComposition(ctxMenu.compositionId);
            ctxMenu = null;
          }}
        >
          <span>Supprimer la chronologie</span>
        </button>

      {:else if ctxMenu.kind === 'track' && comp}
        {@const trk = comp.tracks.find((t) => ctxMenu?.kind === 'track' && t.track_id === ctxMenu.trackId)}
        <div class="tl-ctx-title">Piste · {trk?.name ?? ''}</div>
        <button
          class="tl-ctx-item"
          onclick={() => {
            if (trk) {
              onRename({ kind: 'track', id: trk.track_id, currentName: trk.name, draft: trk.name });
            }
            ctxMenu = null;
          }}
        >
          <span>Renommer…</span>
        </button>
        <button
          class="tl-ctx-item"
          onclick={() => {
            if (trk) void studio.insertTrackRelative(trk.track_id, true);
            ctxMenu = null;
          }}
        >
          <span>Ajouter une piste au-dessus</span>
        </button>
        <button
          class="tl-ctx-item"
          onclick={() => {
            if (trk) void studio.insertTrackRelative(trk.track_id, false);
            ctxMenu = null;
          }}
        >
          <span>Ajouter une piste en dessous</span>
        </button>
        <button
          class="tl-ctx-item"
          disabled={ctxMenu.index === 0}
          onclick={() => {
            if (trk && ctxMenu?.kind === 'track') void studio.moveTrack(trk.track_id, ctxMenu.index - 1);
            ctxMenu = null;
          }}
        >
          <span>Déplacer vers le haut</span>
        </button>
        <button
          class="tl-ctx-item"
          disabled={ctxMenu.index + 1 >= comp.tracks.length}
          onclick={() => {
            if (trk && ctxMenu?.kind === 'track') void studio.moveTrack(trk.track_id, ctxMenu.index + 1);
            ctxMenu = null;
          }}
        >
          <span>Déplacer vers le bas</span>
        </button>
        <div class="tl-ctx-sep"></div>
        <button
          class="tl-ctx-item"
          onclick={() => {
            if (trk) studio.copyTrack(trk.track_id);
            ctxMenu = null;
          }}
        >
          <span>Copier la piste</span>
        </button>
        <button
          class="tl-ctx-item"
          onclick={() => {
            if (trk) void studio.duplicateTrack(trk.track_id);
            ctxMenu = null;
          }}
        >
          <span>Dupliquer la piste</span>
        </button>
        {#if studio.clipboardTrackId}
          <button
            class="tl-ctx-item"
            onclick={() => {
              if (trk) void studio.pasteTrack(trk.track_id, 'duplicate_preserve');
              ctxMenu = null;
            }}
          >
            <span>Coller la piste copiée (nouvelle piste)</span>
          </button>
          <button
            class="tl-ctx-item"
            onclick={() => {
              if (trk) void studio.pasteTrack(trk.track_id, 'duplicate_playhead');
              ctxMenu = null;
            }}
          >
            <span>Coller à la tête de lecture (nouvelle piste)</span>
          </button>
          <button
            class="tl-ctx-item"
            disabled={!trk || trk.locked}
            onclick={() => {
              if (trk) void studio.pasteTrack(trk.track_id, 'merge');
              ctxMenu = null;
            }}
          >
            <span>Coller dans cette piste (fusionner)</span>
          </button>
        {/if}
        <div class="tl-ctx-sep"></div>
        <button
          class="tl-ctx-item"
          class:active={transferSubOpen}
          aria-haspopup="menu"
          aria-expanded={transferSubOpen}
          onmouseenter={(e) => openTransferSubmenu(e.currentTarget)}
          onmouseleave={scheduleCloseSubmenu}
          onclick={(e) => {
            e.stopPropagation();
            if (transferSubOpen) {
              cancelCloseSubmenu();
              transferSubOpen = false;
            } else {
              openTransferSubmenu(e.currentTarget);
            }
          }}
        >
          <span>Transférer vers une chronologie…</span>
          <span class="tl-ctx-arrow" aria-hidden="true">▸</span>
        </button>
        <div class="tl-ctx-sep"></div>
        <button
          class="tl-ctx-item danger"
          disabled={!trk || comp.tracks.length <= 1 || trk.locked}
          onclick={() => {
            if (trk) void studio.deleteTrack(trk.track_id);
            ctxMenu = null;
          }}
        >
          <span>Supprimer la piste</span>
        </button>

      {:else if ctxMenu.kind === 'clip'}
        {@const targetClip = ctxMenu.clip}
        {@const isDisabled = disabledSet.has(targetClip.clipId)}
        {@const isMutedSrc = mutedSourceSet.has(targetClip.clipId)}
        {@const isLinked = linkedClipIds.has(targetClip.clipId)}
        {@const isVisual = targetClip.kind === 'video' || targetClip.kind === 'image'}
        {@const isLiveScene = targetClip.kind === 'video' && (motionCraftLive.isKnownLiveSceneClip(targetClip.clipId) || Boolean((comp as (typeof comp & { motion_craft_recipes?: Record<string, unknown> }) | null)?.motion_craft_recipes?.[targetClip.clipId]) || isMotionCraftHaystack(targetClip.label))}
        {@const variations = comp?.clip_visual_variations?.[targetClip.clipId]}
        {@const canSubrenderClip = targetClip.durationUs >= 1_000_000 && targetClip.durationUs <= 30_000_000}
        <div class="tl-ctx-title" title={targetClip.label}>{targetClip.label}</div>

        {#if isLiveScene}
          <button
            class="tl-ctx-item"
            onclick={() => {
              if (app.studioView === 'montage_video') {
                motionCraftLive.openInPlaceLiveScene(targetClip.clipId);
              } else {
                motionWorkspace.openLiveScene(targetClip.clipId);
              }
              ctxMenu = null;
            }}
          >
            <span>◈ Ouvrir la sous-timeline</span>
          </button>
        {/if}

        <button
          class="tl-ctx-item"
          onclick={() => {
            sendEntityToChat(
              createDragEntity({
                kind: 'clip',
                id: targetClip.clipId,
                label: targetClip.label,
                detail: `${targetClip.kind} · ${(targetClip.startUs / 1_000_000).toFixed(1)}s`,
                startUs: targetClip.startUs,
                endUs: targetClip.startUs + targetClip.durationUs,
                projectId: app.activeProject.projectId,
                compositionId: comp?.composition_id,
              }),
              { openPanel: true },
            );
            ctxMenu = null;
          }}
        >
          <span>Envoyer au Chat</span><span class="tl-ctx-kbd">Ctrl+Maj+J</span>
        </button>
        <div class="tl-ctx-sep"></div>

        <!-- Actions rapides de découpe & édition (L1) -->
        <button
          class="tl-ctx-item"
          onclick={() => {
            const menu = ctxMenu;
            const clickedUs = menu?.kind === 'clip' ? menu.timeUs : studio.playheadUs;
            const clipStart = targetClip.startUs;
            const clipEnd = targetClip.startUs + targetClip.durationUs;
            if (studio.playheadUs <= clipStart + 100_000 || studio.playheadUs >= clipEnd - 100_000) {
              studio.seek(Math.min(Math.max(clickedUs, clipStart + 100_000), clipEnd - 100_000));
            }
            void studio.splitAtPlayhead();
            ctxMenu = null;
          }}
        >
          <span>Couper le clip</span><span class="tl-ctx-kbd">Ctrl+B</span>
        </button>
        <button
          class="tl-ctx-item"
          disabled={!studio.canDeleteSide}
          onclick={() => { void studio.deleteSide('left'); ctxMenu = null; }}
        >
          <span>Supprimer à gauche du curseur</span><span class="tl-ctx-kbd">Q</span>
        </button>
        <button
          class="tl-ctx-item"
          disabled={!studio.canDeleteSide}
          onclick={() => { void studio.deleteSide('right'); ctxMenu = null; }}
        >
          <span>Supprimer à droite du curseur</span><span class="tl-ctx-kbd">W</span>
        </button>
        <div class="tl-ctx-sep"></div>

        <!-- Groupement CapCut 1er niveau (Lot 3) -->
        <button
          class="tl-ctx-item"
          disabled={studio.selectedClipIds.length < 2 && !isLinked}
          onclick={() => { void studio.toggleLinkSelection(targetClip.clipId); ctxMenu = null; }}
        >
          <span>{isLinked ? 'Séparer le groupe' : 'Grouper'}</span><span class="tl-ctx-kbd">{isLinked ? 'Ctrl+Maj+G' : 'Ctrl+G'}</span>
        </button>
        <div class="tl-ctx-sep"></div>

        <!-- Presse-papiers essentiel -->
        <button class="tl-ctx-item" onclick={() => { studio.copySelectedClips(); ctxMenu = null; }}>
          <span>Copier</span><span class="tl-ctx-kbd">Ctrl+C</span>
        </button>
        <button class="tl-ctx-item" onclick={() => { void studio.cutSelectedClips(); ctxMenu = null; }}>
          <span>Couper</span><span class="tl-ctx-kbd">Ctrl+X</span>
        </button>
        <button
          class="tl-ctx-item"
          disabled={studio.clipboardClipIds.length === 0}
          onclick={() => { void studio.pasteClipsAtPlayhead(); ctxMenu = null; }}
        >
          <span>Coller</span><span class="tl-ctx-kbd">Ctrl+V</span>
        </button>
        <button class="tl-ctx-item" onclick={() => { void studio.duplicateClip(targetClip.clipId); ctxMenu = null; }}>
          <span>Dupliquer</span><span class="tl-ctx-kbd">Ctrl+D</span>
        </button>
        <button class="tl-ctx-item" onclick={() => { void studio.toggleClipDisabled(targetClip.clipId); ctxMenu = null; }}>
          <span>{isDisabled ? 'Activer le clip' : 'Désactiver le clip'}</span><span class="tl-ctx-kbd">V</span>
        </button>
        {#if targetClip.kind !== 'audio'}
          <button
            class="tl-ctx-item"
            onclick={() => {
              const ids = studio.selectedClipIds.includes(targetClip.clipId)
                ? studio.selectedClipIds
                : [targetClip.clipId];
              motionWorkspace.openSelectionInStage(ids);
              ctxMenu = null;
            }}
          >
            <span>Mettre en scène (Plateau)</span>
          </button>
        {/if}

        <div class="tl-ctx-sep"></div>

        <!-- Sous-groupe pliable : Transformations & Cadrage (M07) -->
        {#if isVisual}
          <details class="tl-ctx-details">
            <summary class="tl-ctx-summary">
              <span>Transformations &amp; Cadrage</span>
              <span class="tl-ctx-chevron">▸</span>
            </summary>
            <div class="tl-ctx-group-body">
              <button
                class="tl-ctx-item"
                onclick={() => {
                  void studio.updateClipExtended(targetClip.clipId, {
                    variation: { kind: 'FlipHorizontal', enabled: !variations?.flip_horizontal },
                  });
                  ctxMenu = null;
                }}
              >
                <span>{variations?.flip_horizontal ? '✓ ' : ''}Miroir horizontal</span>
              </button>
              <button
                class="tl-ctx-item"
                onclick={() => {
                  void studio.updateClipExtended(targetClip.clipId, {
                    variation: { kind: 'ReframeCrop', enabled: !variations?.reframe_crop },
                  });
                  ctxMenu = null;
                }}
              >
                <span>{variations?.reframe_crop ? '✓ ' : ''}Recadrage +4 %</span>
              </button>
              <button
                class="tl-ctx-item"
                onclick={() => {
                  void studio.updateClipExtended(targetClip.clipId, {
                    variation: { kind: 'SlowZoom', enabled: !variations?.slow_zoom },
                  });
                  ctxMenu = null;
                }}
              >
                <span>{variations?.slow_zoom ? '✓ ' : ''}Zoom lent</span>
              </button>
              <button
                class="tl-ctx-item"
                onclick={() => {
                  void studio.updateClipExtended(targetClip.clipId, {
                    variation: { kind: 'SubtleLook', enabled: !variations?.subtle_look },
                  });
                  ctxMenu = null;
                }}
              >
                <span>{variations?.subtle_look ? '✓ ' : ''}Look doux</span>
              </button>
              <button class="tl-ctx-item" onclick={() => { rotateClipBy(targetClip.clipId, 90); ctxMenu = null; }}>
                <span>Pivoter +90° (horaire)</span>
              </button>
              <button class="tl-ctx-item" onclick={() => { rotateClipBy(targetClip.clipId, -90); ctxMenu = null; }}>
                <span>Pivoter −90° (anti-horaire)</span>
              </button>
              <button class="tl-ctx-item" onclick={() => { void studio.setFraming('fit'); ctxMenu = null; }}>
                <span>Cadrage · Entier</span>
              </button>
              <button class="tl-ctx-item" onclick={() => { void studio.setFraming('fill'); ctxMenu = null; }}>
                <span>Cadrage · Remplir</span>
              </button>
              <button class="tl-ctx-item" onclick={() => { void studio.setFraming('blur'); ctxMenu = null; }}>
                <span>Cadrage · Flou arrière-plan</span>
              </button>
              <button
                class="tl-ctx-item"
                onclick={() => {
                  void studio.updateClipExtended(targetClip.clipId, { resetTransformations: true });
                  ctxMenu = null;
                }}
              >
                <span>Réinitialiser les transformations</span>
              </button>
            </div>
          </details>
        {/if}

        <!-- Sous-groupe pliable : Audio, Attributs & Avancé (M07) -->
        <details class="tl-ctx-details">
          <summary class="tl-ctx-summary">
            <span>Audio, Attributs &amp; Avancé</span>
            <span class="tl-ctx-chevron">▸</span>
          </summary>
          <div class="tl-ctx-group-body">
            {#if targetClip.kind === 'video'}
              <button class="tl-ctx-item" onclick={() => { void studio.toggleClipMuteSource(targetClip.clipId); ctxMenu = null; }}>
                <span>{isMutedSrc ? 'Rétablir l’audio source' : 'Couper l’audio source'}</span>
              </button>
              <button class="tl-ctx-item" onclick={() => { void studio.extractVideoAudio(targetClip.clipId); ctxMenu = null; }}>
                <span>Extraire le son</span><span class="tl-ctx-kbd">Ctrl+Maj+S</span>
              </button>
            {/if}
            <button class="tl-ctx-item" onclick={() => { studio.copyClipAttributes(); ctxMenu = null; }}>
              <span>Copier les attributs</span><span class="tl-ctx-kbd">Ctrl+Maj+C</span>
            </button>
            <button
              class="tl-ctx-item"
              disabled={!studio.clipboardAttributesClipId}
              onclick={() => { void studio.pasteClipAttributes(); ctxMenu = null; }}
            >
              <span>Coller les attributs</span><span class="tl-ctx-kbd">Ctrl+Maj+V</span>
            </button>
            <button class="tl-ctx-item" onclick={() => { onMarkWorkAreaOnSelectedClip(); ctxMenu = null; }}>
              <span>Zone In/Out sur le clip</span><span class="tl-ctx-kbd">X</span>
            </button>
            {#if canSubrenderClip}
              <button
                class="tl-ctx-item"
                onclick={() => {
                  ctxMenu = null;
                  void bridge
                    .call('studio.work_area.subrender', {
                      inUs: targetClip.startUs,
                      outUs: targetClip.startUs + targetClip.durationUs,
                      trackIds: [targetClip.trackId],
                    })
                    .then(() => app.notify('info', 'Rendu test isolé du clip lancé.'))
                    .catch((err) => app.notify('error', String(err)));
                }}
              >
                <span>Rendu test isolé du clip</span>
              </button>
            {/if}
            <button
              class="tl-ctx-item"
              onclick={() => {
                void studio.copyClipContextJson(targetClip.clipId);
                ctxMenu = null;
              }}
            >
              <span>EditPilot · Copier contexte JSON</span>
            </button>
          </div>
        </details>

        <div class="tl-ctx-sep"></div>
        <button class="tl-ctx-item danger" onclick={() => { void studio.deleteSelectedClip(false); ctxMenu = null; }}>
          <span>Supprimer</span><span class="tl-ctx-kbd">Suppr</span>
        </button>
        <button class="tl-ctx-item danger" onclick={() => { void studio.deleteSelectedClip(true); ctxMenu = null; }}>
          <span>Supprimer avec raccord (Ripple)</span><span class="tl-ctx-kbd">Maj+Suppr</span>
        </button>

      {:else if ctxMenu.kind === 'ruler'}
        {@const rulerTimeUs = ctxMenu.timeUs}
        {@const rulerMarkerId = ctxMenu.markerId}
        <div class="tl-ctx-title">Règle · {formatRulerLabel(rulerTimeUs / 1_000_000)}</div>
        <button
          class="tl-ctx-item"
          onclick={() => {
            void studio.addMarkerAtTime(rulerTimeUs, 'Repère');
            ctxMenu = null;
          }}
        >
          <span>Ajouter un marqueur ici</span>
        </button>
        <button
          class="tl-ctx-item danger"
          disabled={!rulerMarkerId}
          onclick={() => {
            if (rulerMarkerId) void studio.deleteMarker(rulerMarkerId);
            ctxMenu = null;
          }}
        >
          <span>Supprimer le marqueur</span>
        </button>
      {/if}
    </div>
  {/key}

  {#if ctxMenu.kind === 'track' && comp && transferSubOpen && transferAnchor}
    {@const trk = comp.tracks.find((t) => ctxMenu?.kind === 'track' && t.track_id === ctxMenu.trackId)}
    {@const otherComps = studio.compositions.filter((c) => c.composition_id !== comp?.composition_id)}
    <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
    <div
      class="tl-ctx-menu tl-ctx-submenu"
      tabindex="-1"
      style="left:{transferAnchor.right - 2}px; top:{transferAnchor.top - 5}px; max-height:calc(100vh - 16px); overflow-y:auto;"
      use:portalToBody
      use:clampToViewport={{
        x: transferAnchor.right - 2,
        y: transferAnchor.top - 5,
        anchorLeft: transferAnchor.left,
        anchorTop: transferAnchor.top,
        flipSide: true,
      }}
      role="menu"
      onmouseenter={cancelCloseSubmenu}
      onmouseleave={scheduleCloseSubmenu}
      onclick={(e) => e.stopPropagation()}
    >
      {#each otherComps as other (other.composition_id)}
        <div class="tl-ctx-subhead" title={other.name}>{other.name}</div>
        <button
          class="tl-ctx-item"
          onclick={() => {
            if (trk) void studio.transferTrack(trk.track_id, 'copy', other.composition_id);
            transferSubOpen = false;
            ctxMenu = null;
          }}
        >
          <span>Copier la piste ici</span>
        </button>
        <button
          class="tl-ctx-item"
          disabled={!trk || comp.tracks.length <= 1 || trk.locked}
          onclick={() => {
            if (trk) void studio.transferTrack(trk.track_id, 'move', other.composition_id);
            transferSubOpen = false;
            ctxMenu = null;
          }}
        >
          <span>Déplacer la piste ici</span>
        </button>
        <div class="tl-ctx-sep"></div>
      {/each}

      <div class="tl-ctx-subhead">Nouvelle chronologie</div>
      <button
        class="tl-ctx-item"
        onclick={() => {
          if (trk) void studio.transferTrack(trk.track_id, 'copy');
          transferSubOpen = false;
          ctxMenu = null;
        }}
      >
        <span>Copier vers une nouvelle chronologie</span>
      </button>
      <button
        class="tl-ctx-item"
        disabled={!trk || comp.tracks.length <= 1 || trk.locked}
        onclick={() => {
          if (trk) void studio.transferTrack(trk.track_id, 'move');
          transferSubOpen = false;
          ctxMenu = null;
        }}
      >
        <span>Déplacer vers une nouvelle chronologie</span>
      </button>
    </div>
  {/if}
{/if}
