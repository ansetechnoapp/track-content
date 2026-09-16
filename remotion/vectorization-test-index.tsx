import React from "react";
import { Composition, registerRoot, type AnyZodObject } from "remotion";
import { VectorizationTest } from "./VectorizationTestComposition";

const VectorizationTestRoot: React.FC = () => (
  <Composition<AnyZodObject, Record<string, never>>
    id="VectorizationTest5s"
    component={VectorizationTest}
    durationInFrames={150}
    fps={30}
    width={1080}
    height={1920}
    defaultProps={{}}
  />
);

registerRoot(VectorizationTestRoot);
