import React from "react";
import { Composition, registerRoot } from "remotion";
import { OverlayIllustrationsComposition, type OverlayRenderProps } from "./OverlayIllustrationsComposition";

const defaultProps: OverlayRenderProps = {
  scenes: [],
  sceneIndex: 0,
  fps: 30,
  width: 1920,
  height: 1080,
};

const OverlayRoot: React.FC = () => (
  <Composition
    id="OverlayIllustrations"
    component={OverlayIllustrationsComposition}
    durationInFrames={90}
    fps={30}
    width={1920}
    height={1080}
    defaultProps={defaultProps}
    calculateMetadata={({ props }) => {
      const scene = props.scenes[props.sceneIndex];
      if (!scene) throw new Error(`Scène overlay ${props.sceneIndex} absente des props.`);
      return {
        durationInFrames: Math.max(1, Math.round(Number(scene.durationSeconds) * Number(props.fps))),
        fps: Number(props.fps),
        width: Number(props.width),
        height: Number(props.height),
      };
    }}
  />
);

registerRoot(OverlayRoot);
