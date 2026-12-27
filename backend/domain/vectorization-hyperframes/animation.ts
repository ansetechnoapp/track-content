import { vectorizationTestTransforms, vectorizeTransforms } from "./timing.ts";
import type { GroupTransforms, HyperFramesCompositionOptions } from "./types.ts";

function safeJson(value: unknown): string {
  return JSON.stringify(value).replace(/</gu, "\\u003c").replace(/\u2028/gu, "\\u2028").replace(/\u2029/gu, "\\u2029");
}

function buildAnimationScript(
  options: HyperFramesCompositionOptions,
  getTransforms: (frame: number) => GroupTransforms,
): string {
  const helper = getTransforms.toString();
  const config = safeJson({
    compositionId: options.compositionId,
    durationFrames: options.durationFrames,
    fps: options.fps,
  });
  return `(() => {
    const config=${config};
    const getTransforms=${helper};
    const root=document.getElementById('root');
    if(!root||!window.gsap)return;
    const groups=new Map([...root.querySelectorAll('[data-motion-group]')].map((node)=>[node.getAttribute('data-motion-group'),node]));
    const clamp=(value,min=0,max=1)=>Math.min(max,Math.max(min,value));
    const setFrame=(frame)=>{
      const transforms=getTransforms(frame);
      for(const [id,transform] of Object.entries(transforms)){
        const node=groups.get(id);
        if(!node)continue;
        const parts=[];
        if(transform.translate)parts.push('translate('+transform.translate[0]+' '+transform.translate[1]+')');
        if(transform.rotate)parts.push('rotate('+transform.rotate[0]+' '+transform.rotate[1]+' '+transform.rotate[2]+')');
        if(transform.scale){const [sx,sy,cx,cy]=transform.scale;parts.push('translate('+cx+' '+cy+') scale('+sx+' '+sy+') translate('+(-cx)+' '+(-cy)+')');}
        node.setAttribute('transform',parts.join(' '));
      }
    };
    const state={frame:0};
    const timeline=gsap.timeline({paused:true});
    timeline.to(state,{frame:config.durationFrames,duration:config.durationFrames/config.fps,ease:'none',onUpdate:()=>setFrame(state.frame)},0);
    window.__timelines[config.compositionId]=timeline;
    setFrame(0);
    timeline.seek(0);
  })();`;
}

export function buildVectorizeAnimation(options: HyperFramesCompositionOptions): string {
  return buildAnimationScript(options, vectorizeTransforms);
}

export function buildVectorizationTestAnimation(options: HyperFramesCompositionOptions): string {
  return buildAnimationScript(options, vectorizationTestTransforms);
}
