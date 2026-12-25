import type { TextClipBoxStyle } from '../../../lib/types';

export { renderVectorRigToSvgMarkup } from '../../../lib/scene-engine/vectorRig';

export function createDefaultShapeRig(
  preset: 'rect' | 'rounded_rect' | 'circle' | 'line' | 'arrow' | 'viewfinder' | 'path_wave',
  colorHex: string
): { label: string; boxStyle: TextClipBoxStyle } {
  const accent = /^#[0-9a-fA-F]{3,8}$/.test(colorHex) ? colorHex : '#22b8cf';
  switch (preset) {
    case 'rect':
      return {
        label: 'Rectangle vectoriel',
        boxStyle: {
          width_percent: 28,
          height_percent: 24,
          vector_rig: {
            version: 1,
            elements: [{ kind: 'rect', x: 4, y: 4, w: 92, h: 92, rx: 0, fill: accent, stroke: 'text', stroke_width: 2 }],
          },
        },
      };
    case 'rounded_rect':
      return {
        label: 'Carte arrondie',
        boxStyle: {
          width_percent: 30,
          height_percent: 24,
          corner_radius_px: 12,
          vector_rig: {
            version: 1,
            elements: [{ kind: 'rect', x: 4, y: 4, w: 92, h: 92, rx: 14, fill: accent, stroke: 'text', stroke_width: 2 }],
          },
        },
      };
    case 'circle':
      return {
        label: 'Cercle vectoriel',
        boxStyle: {
          width_percent: 22,
          height_percent: 22,
          vector_rig: {
            version: 1,
            elements: [{ kind: 'circle', cx: 50, cy: 50, r: 44, fill: accent, stroke: 'text', stroke_width: 2 }],
          },
        },
      };
    case 'line':
      return {
        label: 'Ligne vectorielle',
        boxStyle: {
          width_percent: 36,
          height_percent: 8,
          vector_rig: {
            version: 1,
            elements: [{ kind: 'line', x1: 4, y1: 50, x2: 96, y2: 50, stroke: accent, stroke_width: 6 }],
          },
        },
      };
    case 'arrow':
      return {
        label: 'Flèche vectorielle',
        boxStyle: {
          width_percent: 34,
          height_percent: 16,
          vector_rig: {
            version: 1,
            elements: [
              { kind: 'line', x1: 6, y1: 50, x2: 88, y2: 50, stroke: accent, stroke_width: 5 },
              { kind: 'path', d: 'M 70 24 L 92 50 L 70 76', fill: 'none', stroke: accent, stroke_width: 5, line_cap: 'round' },
            ],
          },
        },
      };
    case 'viewfinder':
      return {
        label: 'Viseur caméra',
        boxStyle: {
          width_percent: 32,
          height_percent: 32,
          vector_rig: {
            version: 1,
            elements: [{ kind: 'viewfinder', corner_size: 18, stroke: accent, stroke_width: 3, rec_dot: true }],
          },
        },
      };
    case 'path_wave':
      return {
        label: 'Tracé vectoriel',
        boxStyle: {
          width_percent: 38,
          height_percent: 20,
          vector_rig: {
            version: 1,
            elements: [
              {
                kind: 'path',
                d: 'M 6 65 Q 28 15 50 50 T 94 35',
                fill: 'none',
                stroke: accent,
                stroke_width: 4,
                line_cap: 'round',
                trim_start: 0,
                trim_end: { from: 0, to: 1, phase: 'intro', easing: 'ease_out' },
              },
            ],
          },
        },
      };
  }
}
