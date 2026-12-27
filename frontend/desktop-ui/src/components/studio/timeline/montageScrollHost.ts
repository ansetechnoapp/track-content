import { studio } from '../../../lib/studio.svelte';
import { motionWorkspace } from '../../../lib/motionWorkspace.svelte';
import { retentionRibbon } from '../../../lib/studio/retentionRibbon.svelte';
import { timelineViewport } from '../../../lib/studio/timelineViewport.svelte';
import { MONTAGE_TRACK_HEIGHT_PX } from './montageTimelineAdapter';

/** Rouvre ce qui cache une piste : groupe template replié, piste discrète ou isolation. */
async function unhideTrack(trackId: string): Promise<void> {
  if (motionWorkspace.shyTrackIds.includes(trackId)) motionWorkspace.toggleShyTrack(trackId);
  const isolation = motionWorkspace.isolationContext;
  if (isolation && !isolation.trackIds.includes(trackId)) motionWorkspace.exitIsolation();
  if (!studio.foldedTemplateHiddenTrackIds().has(trackId)) return;
  const memberIds = new Set(studio.allClips.filter((c) => c.trackId === trackId).map((c) => c.clipId));
  const folded = (studio.activeComp?.template_instances ?? []).find(
    (i) => i.is_collapsed && i.member_clip_ids.some((id) => memberIds.has(id)),
  );
  if (!folded) return;
  await studio.mutate(
    'studio.composition.toggle_template_collapse',
    { instanceId: folded.instance_id, collapsed: false },
    false,
  );
}

/** Déclare la timeline de montage comme cible de « révéler dans la timeline ». */
export function registerMontageScrollHost(
  el: HTMLElement | null | undefined,
  headWidthPx: () => number,
  hiddenTrackIds: () => ReadonlySet<string>,
  syncHScroll: () => void,
): (() => void) | undefined {
  if (!el) return undefined;
  return timelineViewport.registerScrollContainer({
    el,
    headWidthPx,
    syncHScroll,
    unhideTrack,
    rowFor: (_clipId, trackId) => {
      const hidden = hiddenTrackIds();
      const index = (studio.activeComp?.tracks ?? [])
        .filter((t) => !hidden.has(t.track_id))
        .findIndex((t) => t.track_id === trackId);
      if (index < 0) return null;
      // La courbe de rétention couvre le haut du cadre : la ligne doit tenir juste en dessous.
      return {
        topPx: index * MONTAGE_TRACK_HEIGHT_PX,
        heightPx: MONTAGE_TRACK_HEIGHT_PX + retentionRibbon.insetPx,
      };
    },
  });
}
