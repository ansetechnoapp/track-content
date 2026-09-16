import React from "react";
import type { SvgNode } from "./data/vectorization-test-svg";

// Rendu générique de l'arbre SVG vectorisé. Les groupes dont l'id est présent
// dans `transforms` sont enveloppés dans un <g transform> par frame : le SVG
// reste intact et les identifiants sont conservés.
export type GroupTransform = {
  translate?: [number, number];
  rotate?: [number, number, number];
  scale?: [number, number, number, number]; // sx, sy, cx, cy
};

export type GroupTransforms = Record<string, GroupTransform>;

function toSvgTransform(t: GroupTransform): string {
  const parts: string[] = [];
  if (t.translate) {
    parts.push(`translate(${t.translate[0]} ${t.translate[1]})`);
  }
  if (t.rotate) {
    parts.push(`rotate(${t.rotate[0]} ${t.rotate[1]} ${t.rotate[2]})`);
  }
  if (t.scale) {
    const [sx, sy, cx, cy] = t.scale;
    parts.push(
      `translate(${cx} ${cy}) scale(${sx} ${sy}) translate(${-cx} ${-cy})`,
    );
  }
  return parts.join(" ");
}

export function renderSvgTree(
  node: SvgNode,
  transforms: GroupTransforms,
  keyPrefix = "n",
): React.ReactNode {
  if (node.tag === "svg") {
    return node.children.map((child, index) =>
      renderSvgTree(child, transforms, `${keyPrefix}-${index}`),
    );
  }

  const { id, ...restAttrs } = node.attrs ?? {};
  const props: Record<string, unknown> = { ...restAttrs, key: keyPrefix };
  if (id) {
    props.id = id;
  }

  const children = node.children.map((child, index) =>
    renderSvgTree(child, transforms, `${keyPrefix}-${index}`),
  );

  const element = React.createElement(node.tag, props, children);

  if (node.tag === "g" && id && transforms[id]) {
    const transform = toSvgTransform(transforms[id]);
    if (transform) {
      return React.createElement(
        "g",
        { key: `${keyPrefix}-wrap`, transform },
        element,
      );
    }
  }
  return element;
}
