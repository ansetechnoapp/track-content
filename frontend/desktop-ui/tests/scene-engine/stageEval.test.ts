import { describe, expect, it } from 'vitest';
import {
  normalizeAnimationProperty,
  normalizeKeyframeInterpolation,
} from '../../src/lib/scene-engine/stageEval';

describe('scene-engine/stageEval', () => {
  it('normalizes canonical animation property aliases consistently', () => {
    expect(normalizeAnimationProperty('positionX')).toBe('position_x');
    expect(normalizeAnimationProperty('  Position-Y ')).toBe('position_y');
    expect(normalizeAnimationProperty('scale_x')).toBe('scale_x');
    expect(normalizeAnimationProperty('Scale Y')).toBe('scale_y');
    expect(normalizeAnimationProperty('rotation')).toBe('rotation_degrees');
    expect(normalizeAnimationProperty('rotationDegrees')).toBe('rotation_degrees');
    expect(normalizeAnimationProperty('opacity')).toBe('opacity');
  });

  it('normalizes string, snake_case object, and PascalCase CubicBezier interpolations', () => {
    expect(normalizeKeyframeInterpolation(null).kind).toBe('Linear');
    expect(normalizeKeyframeInterpolation(undefined).kind).toBe('Linear');
    expect(normalizeKeyframeInterpolation('hold').kind).toBe('Hold');
    expect(normalizeKeyframeInterpolation('HOLD').kind).toBe('Hold');
    expect(normalizeKeyframeInterpolation('linear').kind).toBe('Linear');

    const snake = normalizeKeyframeInterpolation({
      kind: 'cubic_bezier',
      x1: 0.42,
      y1: 0,
      x2: 0.58,
      y2: 1,
    });
    expect(snake).toEqual({
      kind: 'CubicBezier',
      x1: 0.42,
      y1: 0,
      x2: 0.58,
      y2: 1,
    });

    const pascal = normalizeKeyframeInterpolation({
      CubicBezier: { x1: 0.1, y1: 0.2, x2: 0.8, y2: 0.9 },
    });
    expect(pascal).toEqual({
      kind: 'CubicBezier',
      x1: 0.1,
      y1: 0.2,
      x2: 0.8,
      y2: 0.9,
    });
  });

  it('falls back to finite default control points when CubicBezier contains NaN or Infinity', () => {
    const sanitized = normalizeKeyframeInterpolation({
      kind: 'cubic_bezier',
      x1: Number.NaN,
      y1: Number.POSITIVE_INFINITY,
      x2: 0.7,
      y2: Number.NEGATIVE_INFINITY,
    });
    expect(sanitized.kind).toBe('CubicBezier');
    expect(Number.isFinite(sanitized.x1)).toBe(true);
    expect(Number.isFinite(sanitized.y1)).toBe(true);
    expect(sanitized.x2).toBe(0.7);
    expect(Number.isFinite(sanitized.y2)).toBe(true);
  });
});
