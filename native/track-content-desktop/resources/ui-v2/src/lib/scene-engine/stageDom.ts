/** Pose des `StageNode` dans le DOM : rapiéçage en place, widgets isolés et horloge explicite. */
import type { StageNode } from './domOverlayMarkup';

/** Dernier contenu posé, hors du DOM : comparer évite tout travail quand rien n’a bougé. */
const lastHtml = new WeakMap<Element, string>();
const lastCss = new WeakMap<Element, string>();

function morphAttributes(from: Element, to: Element): void {
  for (const { name } of Array.from(from.attributes)) {
    if (!to.hasAttribute(name)) from.removeAttribute(name);
  }
  for (const { name, value } of Array.from(to.attributes)) {
    if (from.getAttribute(name) !== value) from.setAttribute(name, value);
  }
}

/** Aligne les enfants de `from` sur ceux de `to` sans recréer les nœuds semblables (une image déjà décodée reste). */
function morphChildren(from: ParentNode & Node, to: ParentNode & Node): void {
  const targets = Array.from(to.childNodes);
  targets.forEach((target, index) => {
    const current = from.childNodes[index];
    if (!current) {
      from.appendChild(target);
    } else if (current.nodeType !== target.nodeType || current.nodeName !== target.nodeName) {
      from.replaceChild(target, current);
    } else if (current instanceof Element && target instanceof Element) {
      morphAttributes(current, target);
      morphChildren(current, target);
    } else if (current.nodeValue !== target.nodeValue) {
      current.nodeValue = target.nodeValue;
    }
  });
  while (from.childNodes.length > targets.length) from.removeChild(from.lastChild as ChildNode);
}

export function applyHtml(host: Element, html: string): void {
  const template = host.ownerDocument.createElement('template');
  template.innerHTML = html;
  morphChildren(host, template.content);
}

function applyWidget(host: HTMLElement, node: StageNode): void {
  const existing = host.querySelector<HTMLElement>(':scope > [data-stage-widget]');
  if (!node.widget) {
    existing?.remove();
    return;
  }
  const mount = existing ?? host.ownerDocument.createElement('div');
  const root = mount.shadowRoot ?? mount.attachShadow({ mode: 'open' });
  const source = `<style>${node.widget.css.replace(/<\/style/gi, '')}</style>${node.widget.html}`;
  if (lastHtml.get(mount) !== source) {
    lastHtml.set(mount, source);
    mount.dataset.stageWidget = '';
    mount.style.cssText = 'position:absolute;inset:0;pointer-events:none;';
    root.innerHTML = source;
  }
  if (!existing) host.appendChild(mount);
  // L’heure vient de la composition, jamais de l’horloge de la page.
  for (const animation of root.getAnimations()) {
    animation.pause();
    animation.currentTime = Number(node.clock ?? 0) / 1000;
  }
}

/** Contenu d’un nœud ; le widget vit à côté du balisage pour ne pas être rapiécé avec lui. */
export function applyNodeContent(host: HTMLElement, node: StageNode): void {
  let body = host.querySelector<HTMLElement>(':scope > [data-stage-body]');
  if (!body) {
    body = host.ownerDocument.createElement('div');
    body.dataset.stageBody = '';
    body.style.display = 'contents';
    host.prepend(body);
  }
  if (lastHtml.get(body) !== node.html) {
    applyHtml(body, node.html);
    lastHtml.set(body, node.html);
  }
  if (node.widget || host.querySelector(':scope > [data-stage-widget]')) applyWidget(host, node);
}

/** Action Svelte : `use:stageContent={node}`. */
export function stageContent(host: HTMLElement, node: StageNode) {
  applyNodeContent(host, node);
  return { update: (next: StageNode) => applyNodeContent(host, next) };
}

/** Pose une liste complète de nœuds sous `root` et renvoie ceux qui portent une animation isolée. */
export function applyNodes(root: HTMLElement, nodes: StageNode[]): Map<string, HTMLElement> {
  const existing = new Map<string, HTMLElement>();
  for (const child of Array.from(root.children) as HTMLElement[]) existing.set(child.dataset.nodeKey ?? '', child);
  const placed = new Map<string, HTMLElement>();
  nodes.forEach((node, index) => {
    const host = existing.get(node.key) ?? root.ownerDocument.createElement('div');
    existing.delete(node.key);
    host.dataset.nodeKey = node.key;
    if (host.className !== node.className) host.className = node.className;
    if (lastCss.get(host) !== node.style) {
      lastCss.set(host, node.style);
      host.style.cssText = node.style;
    }
    applyNodeContent(host, node);
    // Replacer un nœud déjà en place rechargerait ses iframes.
    if (root.children[index] !== host) root.insertBefore(host, root.children[index] ?? null);
    placed.set(node.key, host);
  });
  for (const stale of existing.values()) stale.remove();
  return placed;
}
