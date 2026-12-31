import { describe, expect, it } from 'vitest';
import {
  beginCanvasPointerDrag,
  buildEntityToken,
  cancelCanvasPointerDrag,
  createDragEntity,
  disposeCanvasPointerDragListeners,
  entityKindShortLabel,
  hasActiveCanvasPointerDrag,
} from '../../src/lib/dragEntity';

describe('lib/dragEntity', () => {
  it('sanitizes entity tokens and caps length to 32 identifier chars', () => {
    expect(buildEntityToken('clip', 'clip 01/test!')).toBe('[@clip:clip_01_test_]');
    expect(buildEntityToken('media_asset', '   ')).toBe('[@media:item]');
    const longId = 'a'.repeat(50);
    expect(buildEntityToken('storyboard_plan', longId)).toBe(`[@plan:${'a'.repeat(32)}]`);
  });

  it('creates canonical drag entities with localized short labels', () => {
    const entity = createDragEntity({
      kind: 'script_passage',
      id: 'p-42',
      label: 'Introduction Hook',
    });
    expect(entity.token).toBe('[@passage:p-42]');
    expect(entityKindShortLabel(entity.kind)).toBe('Passage');
  });

  it('manages canvas pointer drag lifecycle cleanly without leaking state', () => {
    const entity = createDragEntity({
      kind: 'clip',
      id: 'c-1',
      label: 'Plan 1',
    });
    expect(hasActiveCanvasPointerDrag()).toBe(false);
    beginCanvasPointerDrag(entity, 100, 200);
    expect(hasActiveCanvasPointerDrag()).toBe(true);
    cancelCanvasPointerDrag();
    expect(hasActiveCanvasPointerDrag()).toBe(false);
    disposeCanvasPointerDragListeners();
  });
});
