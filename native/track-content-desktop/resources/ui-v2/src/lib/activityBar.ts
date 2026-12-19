import type { ActivityBarPosition, ActivityDrawerId, ScreenId } from './types';

export function drawerForScreen(screen: ScreenId): ActivityDrawerId | null {
  switch (screen) {
    case 'editing_studio': return 'studio';
    case 'projects':
    case 'import': return 'projects';
    case 'home':
    case 'planner_canvas':
    case 'governance':
    case 'skills_hub':
    case 'agent_scripts':
    case 'production': return 'agents';
    case 'browser':
    case 'hyperframes_studio':
    case 'motion': return 'workspaces';
    case 'settings': return null;
    default: return null;
  }
}

export interface ActivityDrawerMeta {
  id: ActivityDrawerId;
  label: string;
  shortLabel: string;
  icon: string;
  shortcut: string;
  detail: string;
}

export interface ActivityBarPositionMeta {
  id: ActivityBarPosition;
  label: string;
  shortLabel: string;
  desc: string;
}

export const ACTIVITY_BAR_DRAWERS: ActivityDrawerMeta[] = [
  {
    id: 'studio',
    label: 'Studio de montage',
    shortLabel: 'Studio',
    icon: 'film',
    shortcut: 'Ctrl+Maj+1',
    detail: 'Les 10 vues du Studio, projet actif et Bibliothèque',
  },
  {
    id: 'projects',
    label: 'Projets',
    shortLabel: 'Projets',
    icon: 'folder',
    shortcut: 'Ctrl+Maj+2',
    detail: 'Rechercher, ouvrir et gérer les projets actifs et archivés',
  },
  {
    id: 'agents',
    label: 'Agents & Production',
    shortLabel: 'Agents',
    icon: 'sparkles',
    shortcut: 'Ctrl+Maj+3',
    detail: 'Accueil agents, Scripts, Veille & Radar et outils Copilote',
  },
  {
    id: 'workspaces',
    label: 'Espaces & Moteurs',
    shortLabel: 'Espaces',
    icon: 'grid',
    shortcut: 'Ctrl+Maj+4',
    detail: 'Navigateur intégré, HyperFrames Studio et Bibliothèque Motion',
  },
  {
    id: 'activity',
    label: 'Activité & Sync',
    shortLabel: 'Activité',
    icon: 'bell',
    shortcut: 'Ctrl+Maj+5',
    detail: 'Messages de rendu, Google Drive et Contexte actif',
  },
];

export const ACTIVITY_DRAWER_ORDER: ActivityDrawerId[] = ACTIVITY_BAR_DRAWERS.map((d) => d.id);

export const ACTIVITY_BAR_POSITIONS: ActivityBarPositionMeta[] = [
  {
    id: 'bottom',
    label: 'En bas du panneau',
    shortLabel: 'En bas',
    desc: 'Compacte au pied de la barre latérale — largeur maximale pour la timeline.',
  },
  {
    id: 'side',
    label: 'À gauche (rail vertical)',
    shortLabel: 'Rail gauche',
    desc: 'Rail permanent à gauche, reste accessible même panneau latéral replié.',
  },
  {
    id: 'top',
    label: 'En haut du panneau',
    shortLabel: 'En haut',
    desc: 'Barre horizontale rapide juste sous le sélecteur Track Content.',
  },
  {
    id: 'hidden',
    label: 'Masquée (Mode Focus)',
    shortLabel: 'Masquée',
    desc: 'Navigation via Ctrl+Maj+1–5 ou Menu → Affichage.',
  },
];

const DRAWER_SET = new Set<string>(ACTIVITY_DRAWER_ORDER);
const POSITION_SET = new Set<string>(ACTIVITY_BAR_POSITIONS.map((p) => p.id));

export function isActivityDrawerId(value: string): value is ActivityDrawerId {
  return DRAWER_SET.has(value);
}

export function isActivityBarPosition(value: string): value is ActivityBarPosition {
  return POSITION_SET.has(value);
}

export function activityDrawerMeta(id: ActivityDrawerId): ActivityDrawerMeta {
  return ACTIVITY_BAR_DRAWERS.find((item) => item.id === id) ?? ACTIVITY_BAR_DRAWERS[0];
}
