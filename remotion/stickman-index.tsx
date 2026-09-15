import React from "react";
import { Composition, registerRoot, type AnyZodObject } from "remotion";
import { StickmanDemoComposition, type StickmanDemoProps } from "./StickmanDemoComposition";

export const StickmanDemoRoot: React.FC = () => (
  <Composition<AnyZodObject, StickmanDemoProps>
    id="StickmanDemo"
    component={StickmanDemoComposition}
    durationInFrames={60 * 30}
    fps={30}
    width={1080}
    height={1920}
    defaultProps={{}}
  />
);

registerRoot(StickmanDemoRoot);
