export type SvgNode = {
  tag: string;
  attrs: Record<string, string>;
  children: SvgNode[];
};

export type GroupTransform = {
  translate?: [number, number];
  rotate?: [number, number, number];
  scale?: [number, number, number, number];
};

export type GroupTransforms = Record<string, GroupTransform>;

export type HyperFramesCompositionOptions = {
  compositionId: string;
  durationFrames: number;
  fps: number;
  width: number;
  height: number;
  stylesheetHref: string;
  gsapHref: string;
};
