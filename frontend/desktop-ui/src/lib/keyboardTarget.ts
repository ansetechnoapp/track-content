/**
 * Helpers partagés de filtrage des cibles clavier éditables, composition IME
 * et modificateur AltGr (clavier AZERTY Windows).
 */

export const EDITABLE_CONTENT_SELECTOR =
  'input, textarea, select, [contenteditable="true"], [contenteditable=""], [contenteditable="plaintext-only"]';

const CONTENT_EDITABLE_ANCESTOR_SELECTOR =
  '[contenteditable="true"], [contenteditable=""], [contenteditable="plaintext-only"]';

/** Résout l'élément DOM le plus proche d'une cible d'événement (y compris `Node.TEXT_NODE`). */
export function resolveEventElement(target: EventTarget | null): HTMLElement | null {
  if (!target) return null;
  if (target instanceof HTMLElement) return target;
  if (typeof Node !== 'undefined' && target instanceof Node) {
    return target.parentElement;
  }
  return null;
}

/**
 * Retourne vrai si la frappe provient d'un champ texte natif ou d'une zone `contenteditable`
 * (y compris un nœud texte ou une pilule interne `contenteditable="false"` dans le compositeur).
 */
export function isEditableKeyboardTarget(target: EventTarget | null): boolean {
  const el = resolveEventElement(target);
  if (!el) return false;
  const tag = el.tagName;
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true;
  if (el.isContentEditable) return true;
  return Boolean(el.closest(CONTENT_EDITABLE_ANCESTOR_SELECTOR));
}

/** Détecte `AltGr` sur clavier Windows AZERTY (`AltGraph` ou combinaison `Ctrl + Alt`). */
export function isAltGrModified(event: KeyboardEvent): boolean {
  return Boolean(event.getModifierState?.('AltGraph')) || (event.ctrlKey && event.altKey);
}

/** Détecte une composition IME ou touche morte (`^`, `¨`, saisie asiatique) en cours. */
export function isImeComposing(event: KeyboardEvent): boolean {
  return Boolean(event.isComposing) || event.keyCode === 229;
}
