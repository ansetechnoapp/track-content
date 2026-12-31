import { describe, expect, it } from 'vitest';
import {
  MOTION_PATTERNS,
  isMotionPattern,
  motionPatternMarkup,
  type MotionPatternSpec,
} from '../../src/lib/scene-engine/motionPatterns';

describe('scene-engine/motionPatterns', () => {
  it('registers all 13 procedural motion patterns and validates names strictly', () => {
    expect(MOTION_PATTERNS).toHaveLength(13);
    for (const name of MOTION_PATTERNS) {
      expect(isMotionPattern(name)).toBe(true);
    }
    expect(isMotionPattern('unknown_pattern')).toBe(false);
    expect(isMotionPattern('')).toBe(false);
    expect(isMotionPattern(null)).toBe(false);
    expect(isMotionPattern(undefined)).toBe(false);
  });

  it('produces non-empty deterministic SVG markup for every registered pattern', () => {
    for (const pattern of MOTION_PATTERNS) {
      const spec: MotionPatternSpec = {
        pattern,
        text: 'Benchmark 2026',
        accent: '#7ac8c5',
        surface: '#111318',
        border: '#2d3748',
        strokeWidth: 2,
      };
      const first = motionPatternMarkup(spec, 0.5, 0.8);
      const second = motionPatternMarkup(spec, 0.5, 0.8);
      expect(first.length).toBeGreaterThan(20);
      expect(first).toBe(second);
      expect(first).not.toContain('NaN');
      expect(first).not.toContain('undefined');
    }
  });

  it('clamps out-of-range progress/intro values and falls back on empty colors', () => {
    const markup = motionPatternMarkup(
      {
        pattern: 'paper_grain_backdrop',
        text: '',
        accent: '',
        surface: '',
        border: '',
        strokeWidth: -5,
      },
      999,
      -42,
    );
    expect(markup).toContain('#0a0c10');
    expect(markup).not.toContain('NaN');
  });
});
