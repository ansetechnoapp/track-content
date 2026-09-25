import React from "react";
import { Composition, registerRoot } from "remotion";
import { CodexTrainingComposition } from "./CodexTrainingComposition";

const Root: React.FC = () => (
  <Composition
    id="CodexTraining"
    component={CodexTrainingComposition}
    durationInFrames={1800}
    fps={30}
    width={1080}
    height={1920}
  />
);

registerRoot(Root);

