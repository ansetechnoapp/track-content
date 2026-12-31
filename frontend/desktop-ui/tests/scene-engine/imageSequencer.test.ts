import { describe, expect, it } from 'vitest';
import {
  imageSequencerMarkup,
  sequencerSlotAt,
} from '../../src/lib/scene-engine/imageSequencer';
import type { ImageSequencerInstance } from '../../src/lib/types';

function makeInstance(layout: ImageSequencerInstance['layout']): ImageSequencerInstance {
  return {
    instance_id: 'seq-1',
    track_id: 'track-v1',
    start_us: 1_000_000,
    duration_us: 3_000_000,
    layout,
    accent_color: '#7AC8C5',
    slots: [
      { slot_id: 's0', asset_id: 'asset-a', duration_us: 1_000_000, crop_mode: 'cover', custom_label: 'Plan <1>' },
      { slot_id: 's1', asset_id: 'asset-b', duration_us: 1_000_000, crop_mode: 'contain', custom_label: 'Plan 2' },
      { slot_id: 's2', asset_id: 'asset-c', duration_us: 1_000_000, crop_mode: 'cover', custom_label: 'Plan 3' },
    ],
  } as ImageSequencerInstance;
}

describe('scene-engine/imageSequencer', () => {
  it('resolves active slot index strictly inside [start_us, start_us + duration_us)', () => {
    const inst = makeInstance('full_bleed');
    expect(sequencerSlotAt(inst, 999_999)).toBeNull();
    expect(sequencerSlotAt(inst, 1_000_000)).toBe(0);
    expect(sequencerSlotAt(inst, 1_999_999)).toBe(0);
    expect(sequencerSlotAt(inst, 2_000_000)).toBe(1);
    expect(sequencerSlotAt(inst, 3_500_000)).toBe(2);
    expect(sequencerSlotAt(inst, 4_000_000)).toBeNull();
  });

  it('renders escaped HTML markup across all 7 layouts without throwing', () => {
    const layouts: Array<ImageSequencerInstance['layout']> = [
      'full_bleed',
      'detail_pair',
      'collage_three',
      'split_compare',
      'filmstrip',
      'annotated_card',
      'timeline_axis',
    ];
    for (const layout of layouts) {
      const html = imageSequencerMarkup(
        makeInstance(layout),
        0,
        (id) => `http://127.0.0.1/api/media?id=${id}`,
      );
      expect(html).toContain('asset-a');
      expect(html).toContain('Plan &lt;1&gt;');
      expect(html).not.toContain('Plan <1>');
    }
  });
});
