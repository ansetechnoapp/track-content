import React from "react";
import { AbsoluteFill, useCurrentFrame } from "remotion";
import { SVG_TREE } from "./data/vectorize-job-svg";
import { vectorizeTransforms } from "./vectorize-animation";
import { renderSvgTree } from "./VectorizationTestSvg";

// Composition de l'outil /tools?tool=vectorize : rend l'arbre SVG du job courant
// (généré dans remotion/data/vectorize-job-svg.ts par tools/vectorize-render-job.mjs)
// et applique l'animation générique des trois couches background/character/prop.
export const Vectorize: React.FC = () => {
  const frame = useCurrentFrame();
  const transforms = vectorizeTransforms(frame);

  if (!SVG_TREE) {
    // Aucun job de rendu n'a encore écrit son arbre : état de secours visible.
    return (
      <AbsoluteFill style={{ backgroundColor: "#cde8ff", justifyContent: "center", alignItems: "center" }}>
        <p style={{ color: "#2d3a5c", fontSize: 40 }}>Aucun SVG vectorisé</p>
      </AbsoluteFill>
    );
  }

  return (
    <AbsoluteFill style={{ backgroundColor: "#cde8ff" }}>
      <svg
        width={1080}
        height={1920}
        viewBox="0 0 1080 1920"
        style={{ width: "100%", height: "100%" }}
      >
        {renderSvgTree(SVG_TREE, transforms)}
      </svg>
    </AbsoluteFill>
  );
};
