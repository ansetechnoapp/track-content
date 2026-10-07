import { boundedFrame } from "./timing.ts";
import type { SeekableFrameHyperFramesProps } from "./types.ts";

function safeJson(value: unknown): string {
  return JSON.stringify(value).replace(/</gu, "\\u003c").replace(/\u2028/gu, "\\u2028").replace(/\u2029/gu, "\\u2029");
}

export function buildSeekableFrameAnimation(props: Pick<SeekableFrameHyperFramesProps, "compositionId" | "fps" | "frames">): string {
  const id = safeJson(props.compositionId);
  const frames = safeJson(props.frames);
  const last = props.frames.length - 1;
  return `(()=>{const id=${id};const frames=${frames};const stage=document.getElementById('frame-stage');if(!stage||!window.gsap||!frames.length)return;window.__timelines=window.__timelines||{};const state={frame:0};const paint=(frame)=>{const index=Math.max(0,Math.min(${last},Math.floor(frame+0.00001)));stage.innerHTML=frames[index]};const timeline=gsap.timeline({paused:true});timeline.to(state,{frame:${props.frames.length},duration:${props.frames.length}/${props.fps},ease:'none',onUpdate:()=>paint(state.frame)},0);window.__timelines[id]=timeline;paint(0);timeline.seek(0)})();`;
}

export { boundedFrame };
