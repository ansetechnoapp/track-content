import type { MocapCompositionOptions } from "./types.ts";

function safeJson(value: unknown): string {
  return JSON.stringify(value).replace(/</gu, "\\u003c").replace(/\u2028/gu, "\\u2028").replace(/\u2029/gu, "\\u2029");
}

export function buildMocapAnimation(options: MocapCompositionOptions, frames: string[], fps: number): string {
  const config = safeJson({ compositionId: options.compositionId, durationFrames: frames.length, fps, frames });
  return `(()=>{const config=${config};const root=document.getElementById('root');const stage=document.getElementById('mocap-scene');if(!root||!stage||!window.gsap)return;const state={frame:0};const paint=(frame)=>{const index=Math.max(0,Math.min(config.frames.length-1,Math.floor(frame+0.00001)));stage.innerHTML=config.frames[index]};const timeline=gsap.timeline({paused:true});timeline.to(state,{frame:config.durationFrames,duration:config.durationFrames/config.fps,ease:'none',onUpdate:()=>paint(state.frame)},0);window.__timelines[config.compositionId]=timeline;paint(0);timeline.seek(0)})();`;
}
