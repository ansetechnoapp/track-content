/** Mises en page du séquenceur d’images : une image fixe par slot, sept gabarits. */
import type { ImageSequencerInstance, ImageSequencerSlot } from '../types';
import { escapeXmlAttr } from './vectorRig';

export type AssetUrl = (assetId: string) => string;

const BACK = '#07111b';
const LABEL = 'position:absolute;color:#fff;background:#08111fcc;';

/** Slot affiché à `timeUs`, ou `null` hors du conteneur. */
export function sequencerSlotAt(instance: ImageSequencerInstance, timeUs: number): number | null {
  const slots = instance.slots ?? [];
  if (slots.length === 0 || timeUs < instance.start_us || timeUs >= instance.start_us + instance.duration_us) return null;
  let cursor = instance.start_us;
  for (let index = 0; index < slots.length; index += 1) {
    cursor += slots[index].duration_us;
    if (timeUs < cursor) return index;
  }
  return slots.length - 1;
}

function tile(slot: ImageSequencerSlot | undefined, assetUrl: AssetUrl, style = ''): string {
  const cell = `position:relative;width:100%;height:100%;min-width:0;min-height:0;overflow:hidden;background:#0b2030;${style}`;
  if (!slot?.asset_id) return `<div style="${cell}"></div>`;
  const fit = slot.crop_mode === 'contain' ? 'contain' : 'cover';
  const label = slot.custom_label
    ? `<span style="${LABEL}left:4%;bottom:4%;padding:6px 14px;border-radius:8px;font-weight:700;font-size:24px">${escapeXmlAttr(slot.custom_label)}</span>`
    : '';
  return `<div style="${cell}"><img alt="" draggable="false" crossorigin="anonymous" src="${escapeXmlAttr(assetUrl(slot.asset_id))}" style="position:absolute;inset:0;width:100%;height:100%;object-fit:${fit}">${label}</div>`;
}

function grid(columns: string, rows: string, gap: string, content: string): string {
  return `<div style="position:absolute;inset:0;box-sizing:border-box;display:grid;grid-template-columns:${columns};grid-template-rows:${rows};gap:${gap};padding:${gap};background:${BACK}">${content}</div>`;
}

export function imageSequencerMarkup(instance: ImageSequencerInstance, index: number, assetUrl: AssetUrl): string {
  const slots = instance.slots ?? [];
  const at = (offset: number, style = '') => tile(slots[index + offset], assetUrl, style);
  const accent = /^#[0-9a-f]{6}$/i.test(instance.accent_color ?? '') ? String(instance.accent_color) : '#EF476F';
  switch (instance.layout ?? 'full_bleed') {
    case 'detail_pair':
      return grid('1.75fr 1fr', '1fr 1fr', '1.2%', at(0, 'grid-row:1 / span 2;') + at(-1) + at(1));
    case 'collage_three':
      return grid('1.55fr 1fr', '1fr 1fr', '1%', at(0, 'grid-row:1 / span 2;') + at(1) + at(2));
    case 'split_compare':
      return grid('1fr 1fr', '1fr', '1%', at(0) + at(1));
    case 'filmstrip':
      return grid('1fr', '1fr 23%', '1%', `${at(0)}<div style="display:grid;grid-template-columns:repeat(3,1fr);gap:1%">${at(-1)}${at(0)}${at(1)}</div>`);
    case 'annotated_card':
      return `<div style="position:absolute;inset:0;box-sizing:border-box;display:grid;place-items:center;background:${BACK};padding:5%"><div style="position:relative;width:88%;height:88%;border:3px solid ${accent};box-shadow:0 0 0 12px ${accent}22;border-radius:18px;overflow:hidden">${at(0)}<span style="${LABEL}top:4%;left:4%;padding:10px 20px;border-radius:999px;font-weight:800;font-size:28px">${escapeXmlAttr(slots[index]?.custom_label || 'DÉTAIL')}</span></div></div>`;
    case 'timeline_axis':
      return `${at(0, 'position:absolute;inset:0;')}<div style="position:absolute;box-sizing:border-box;left:5%;right:5%;bottom:6%;height:12px;border-radius:99px;background:#08111fcc;overflow:hidden;border:1px solid #ffffff77"><div style="height:100%;width:${Math.round(((index + 1) / slots.length) * 100)}%;background:${accent}"></div></div><span style="${LABEL}right:5%;bottom:9%;padding:6px 14px;border-radius:8px;font-weight:700;font-size:24px">${index + 1} / ${slots.length}</span>`;
    default:
      return at(0, 'position:absolute;inset:0;');
  }
}
