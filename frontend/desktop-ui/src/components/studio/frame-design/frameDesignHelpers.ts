import type { FrameLayer } from '../../../lib/frameDesignStore.svelte';

export function formatTimecode(timecodeUs: number): string {
	const totalSec = Math.max(0, timecodeUs / 1_000_000);
	const mins = Math.floor(totalSec / 60);
	const secs = Math.floor(totalSec % 60);
	const tenths = Math.floor((totalSec - Math.floor(totalSec)) * 10);
	return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${tenths}`;
}

export function computeParallaxTransform(layer: FrameLayer, pointerX: number, pointerY: number, active: boolean): string {
	const px = active ? pointerX * layer.zDepth * 28 : 0;
	const py = active ? pointerY * layer.zDepth * 16 : 0;
	return `translate3d(${px.toFixed(1)}px, ${py.toFixed(1)}px, 0) scale(${layer.scaleX}, ${layer.scaleY}) rotate(${layer.rotationDeg}deg)`;
}

export function computeGradeFilter(layer: FrameLayer): string {
	const g = layer.grade ?? { brightness: 0, contrast: 0, saturation: 0, blurPx: 0 };
	const b = Math.max(0.1, 1 + (g.brightness ?? 0));
	const c = Math.max(0.1, 1 + (g.contrast ?? 0));
	const s = Math.max(0, 1 + (g.saturation ?? 0));
	const bl = Math.max(0, g.blurPx ?? 0);
	return `brightness(${b.toFixed(2)}) contrast(${c.toFixed(2)}) saturate(${s.toFixed(2)}) blur(${bl.toFixed(1)}px)`;
}

export function rgbToHex(r: number, g: number, b: number): string {
	return (
		'#' +
		[r, g, b]
			.map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0'))
			.join('')
	);
}

export const CAMERA_PRESETS = [
	{ id: 'parallax_push_in', label: 'Push-In Parallaxe' },
	{ id: 'parallax_drift_lr', label: 'Travelling G→D' },
	{ id: 'rack_focus_subject', label: 'Rack Focus Sujet' },
	{ id: 'dramatic_reveal', label: 'Révélation Dramatique' },
	{ id: 'static_clean', label: 'Fixe Propre' }
] as const;

export const SEMANTIC_PLACEMENTS = [
	{ id: 'behind_subject', label: 'Derrière sujet' },
	{ id: 'centered', label: 'Centrer' },
	{ id: 'top_left_safe', label: 'Haut-Gauche' },
	{ id: 'top_right_safe', label: 'Haut-Droite' },
	{ id: 'bottom_left_safe', label: 'Bas-Gauche' },
	{ id: 'bottom_right_safe', label: 'Bas-Droite' }
] as const;

export const STUDIO_TOOLS = [
	{ id: 'select', label: 'V · Sélection' },
	{ id: 'wand', label: 'W · Baguette Chroma' },
	{ id: 'eraser', label: 'E · Gomme Magique' },
	{ id: 'text', label: 'T · Texte' },
	{ id: 'rect', label: 'R · Forme' },
	{ id: 'arrow', label: 'A · Flèche' }
] as const;
