import { drawExportFrame, drawHouseExportFrame, drawHouseVideoFrame } from "../../lib/motion-export-canvas.ts";
import type { MotionSequenceHyperFramesProps } from "./types.ts";
import { buildMotionSequenceSchedule, motionSequenceDuration } from "./timing.ts";

function safeJson(value: unknown): string {
  return JSON.stringify(value).replace(/</gu, "\\u003c").replace(/\u2028/gu, "\\u2028").replace(/\u2029/gu, "\\u2029");
}

/** Builds a paused GSAP timeline whose onUpdate redraws the legacy canvas renderer at the sought time. */
export function buildMotionSequenceAnimation(props: MotionSequenceHyperFramesProps): string {
  const config = safeJson({
    schedule: buildMotionSequenceSchedule(props).map(({ sequence, values, start, duration }) => ({ sequence, values, start, duration })),
    duration: motionSequenceDuration(props), width: props.width, height: props.height, fps: props.fps,
    palette: props.palette, accent: props.accent, secondary: props.secondary, font: props.font,
    backgroundMode: props.backgroundMode, backgroundColor: props.backgroundColor,
    animationMode: props.animationMode, intensity: props.intensity, transparent: props.transparent,
    hasHouseVideo: Boolean(props.houseVideoUrl), hasAudio: Boolean(props.audioUrl),
  });
  const drawingFunctions = [drawHouseExportFrame, drawExportFrame, drawHouseVideoFrame]
    .map((fn) => `const ${fn.name} = ${fn.toString()};`).join("\n");

  return `(() => {
    const config=${config};
    ${drawingFunctions}
    const root=document.querySelector('[data-composition-id="motion-sequence"]');
    const canvas=document.getElementById('sequence-canvas');
    const context=canvas?.getContext('2d',{alpha:true});
    const video=document.getElementById('sequence-video');
    const clamp=(value,min=0,max=1)=>Math.min(max,Math.max(min,value));
    if(!root||!context) return;
    const duration=Math.max(1/config.fps,config.duration);
    const draw=(seconds)=>{
      const time=clamp(seconds,0,duration);
      let index=config.schedule.findIndex((entry)=>time>=entry.start&&time<entry.start+entry.duration);
      if(index<0) index=config.schedule.length-1;
      const entry=config.schedule[index];
      if(!entry) return;
      const progress=clamp((time-entry.start)/entry.duration);
      if(entry.sequence.key==='house-5s-pro'&&video){
        if(video.readyState>=2&&Number.isFinite(video.duration)&&video.duration>0){
          const target=(progress*video.duration)%video.duration;
          if(Math.abs(video.currentTime-target)>1/config.fps) video.currentTime=target;
        }
        drawHouseVideoFrame(context,config.width,config.height,progress,video,config.accent,config.secondary,config.font);
      } else {
        drawExportFrame(context,config.width,config.height,progress,entry.sequence,entry.values,config.palette,config.accent,config.secondary,config.font,config.backgroundMode,config.backgroundColor,config.animationMode,config.intensity,config.transparent);
      }
    };
    const state={seconds:0};
    const timeline=gsap.timeline({paused:true});
    timeline.to(state,{seconds:duration,duration,ease:'none',onUpdate:()=>draw(state.seconds)},0);
    window.__timelines=window.__timelines||{};
    window.__timelines['motion-sequence']=timeline;
    window.addEventListener('message',(event)=>{
      if(event.source!==window.parent||event.data?.type!=='motion-sequence-hyperframes-seek') return;
      timeline.pause().time(clamp(Number(event.data.seconds)||0,0,duration),false);
    });
    draw(0);
    timeline.seek(0);
    if(video){ video.muted=true; video.loop=true; video.play().catch(()=>{}); }
    const audio=document.getElementById('sequence-audio');
    if(audio) audio.play().catch(()=>{});
  })();`;
}
