import React from "react";
import { Composition, registerRoot, type AnyZodObject } from "remotion";
import { Vectorize } from "./VectorizeComposition";

const VectorizeRoot: React.FC = () => (
  <Composition<AnyZodObject, Record<string, never>>
    id="Vectorize5s"
    component={Vectorize}
    durationInFrames={150}
    fps={30}
    width={1080}
    height={1920}
    defaultProps={{}}
  />
);

registerRoot(VectorizeRoot);
