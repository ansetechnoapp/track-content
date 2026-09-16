import React from "react";
import { AbsoluteFill, useCurrentFrame } from "remotion";
import { SVG_TREE } from "./data/vectorization-test-svg";
import { vectorizationTestTransforms } from "./vectorization-test-animation";
import { renderSvgTree } from "./VectorizationTestSvg";

// Composition du test de vectorisation : 150 frames à 30 fps = 5 secondes.
// L'arbre SVG provient d'optimized.svg (identifiants préservés) et l'animation
// cible uniquement les identifiants de groupes via des enveloppes par frame.
export const VectorizationTest: React.FC = () => {
  const frame = useCurrentFrame();
  const transforms = vectorizationTestTransforms(frame);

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
