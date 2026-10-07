import type { GroupTransforms, SvgNode } from "./types.ts";

const VOID_SVG_ELEMENTS = new Set(["path", "circle", "rect", "line", "polyline", "polygon", "ellipse", "use", "image", "stop"]);

function escapeMarkup(value: string): string {
  return value.replace(/[&"<>']/gu, (character) => ({
    "&": "&amp;", '"': "&quot;", "<": "&lt;", ">": "&gt;", "'": "&#39;",
  })[character] || character);
}

function renderNode(node: SvgNode, animatedGroups: ReadonlySet<string>): string {
  if (node.tag === "#text") return escapeMarkup(node.attrs.value || "");
  const attributes = Object.entries(node.attrs || {})
    .map(([name, value]) => ` ${name}="${escapeMarkup(value)}"`)
    .join("");
  const children = (node.children || []).map((child) => renderNode(child, animatedGroups)).join("");
  const element = VOID_SVG_ELEMENTS.has(node.tag)
    ? `<${node.tag}${attributes}/>`
    : `<${node.tag}${attributes}>${children}</${node.tag}>`;
  const id = node.attrs?.id;
  return node.tag === "g" && id && animatedGroups.has(id)
    ? `<g data-motion-group="${escapeMarkup(id)}">${element}</g>`
    : element;
}

export function buildSvgMarkup(tree: SvgNode, transforms: GroupTransforms): string {
  const root = tree.tag === "svg" ? tree : null;
  const content = root ? root.children.map((node) => renderNode(node, new Set(Object.keys(transforms)))).join("") : renderNode(tree, new Set(Object.keys(transforms)));
  return `<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1920" viewBox="${escapeMarkup(root?.attrs?.viewBox || "0 0 1080 1920")}" role="img" aria-label="Illustration vectorisée animée">${content}</svg>`;
}
