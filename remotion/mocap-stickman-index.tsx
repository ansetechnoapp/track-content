import React from "react";
import { Composition, registerRoot, type AnyZodObject } from "remotion";
import { MocapStickmanComposition, type MocapStickmanProps } from "./MocapStickmanComposition";

const MocapStickmanRoot: React.FC = () => (
  <Composition<AnyZodObject, MocapStickmanProps>
    id="MocapStickman5s"
    component={MocapStickmanComposition}
    durationInFrames={150}
    fps={30}
    width={1080}
    height={1920}
    defaultProps={{ preset: "signature" }}
  />
);

registerRoot(MocapStickmanRoot);
