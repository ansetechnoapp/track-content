export interface ResolvedTimelinePalette {
  bgCanvas: string;
  bgPanel: string;
  bgSurface: string;
  separator: string;
  textPrimary: string;
  textSecondary: string;
  textMuted: string;
  accent: string;
  success: string;
  warning: string;
  error: string;
  trackVideo: string;
  trackText: string;
  trackAudio: string;
  trackTemplate: string;
}

let cachedThemeKey: string | null = null;
let cachedPalette: ResolvedTimelinePalette | null = null;

function readVar(styles: CSSStyleDeclaration, name: string, fallback: string): string {
  const value = styles.getPropertyValue(name).trim();
  return value || fallback;
}

export function resolveTimelinePalette(root?: HTMLElement | null): ResolvedTimelinePalette {
  const target = root ?? (typeof document !== 'undefined' ? document.documentElement : null);
  const themeKey = target?.getAttribute('data-theme') ?? 'default';

  if (cachedPalette && cachedThemeKey === themeKey) {
    return cachedPalette;
  }

  const styles = target ? getComputedStyle(target) : null;
  const fallback = (v: string) => v;
  const get = (name: string, fb: string) => (styles ? readVar(styles, name, fb) : fallback(fb));

  const palette: ResolvedTimelinePalette = {
    bgCanvas: get('--bg-canvas', '#0f1115'),
    bgPanel: get('--bg-panel', '#161920'),
    bgSurface: get('--bg-surface', '#1f242e'),
    separator: get('--separator', '#2a303d'),
    textPrimary: get('--text-primary', '#f1f5f9'),
    textSecondary: get('--text-secondary', '#cbd5e1'),
    textMuted: get('--text-muted', '#94a3b8'),
    accent: get('--accent', '#22b8cf'),
    success: get('--success', '#22c55e'),
    warning: get('--warning', '#f59e0b'),
    error: get('--error', '#ef4444'),
    trackVideo: get('--track-video', '#3b82f6'),
    trackText: get('--track-text', '#a855f7'),
    trackAudio: get('--track-audio', '#14b8a6'),
    trackTemplate: get('--track-template', '#f97316'),
  };

  cachedThemeKey = themeKey;
  cachedPalette = palette;
  return palette;
}

export function invalidateTimelinePaletteCache(): void {
  cachedThemeKey = null;
  cachedPalette = null;
}

export function resolveTokenColor(
  palette: ResolvedTimelinePalette,
  token: string | undefined,
  fallbackKind: 'video' | 'audio' | 'text' | 'template' | 'reference' | 'markers',
): string {
  if (token) {
    switch (token) {
      case '--accent':
        return palette.accent;
      case '--success':
        return palette.success;
      case '--warning':
        return palette.warning;
      case '--error':
        return palette.error;
      case '--track-video':
        return palette.trackVideo;
      case '--track-text':
        return palette.trackText;
      case '--track-audio':
        return palette.trackAudio;
      case '--track-template':
        return palette.trackTemplate;
      default:
        break;
    }
  }
  switch (fallbackKind) {
    case 'video':
    case 'reference':
      return palette.trackVideo;
    case 'audio':
      return palette.trackAudio;
    case 'text':
      return palette.trackText;
    case 'template':
      return palette.trackTemplate;
    case 'markers':
    default:
      return palette.accent;
  }
}
