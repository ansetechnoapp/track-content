import type { DynamicTextDraft, DynamicTextTemplate } from "../dynamic-text.ts";
import { buildDynamicTextSchedule, dynamicTextAccentColor, dynamicTextDuration } from "./timing.ts";
import type { DynamicTextHyperFramesProps } from "./types.ts";

function safeJson(value: unknown): string {
  return JSON.stringify(value).replace(/</gu, "\\u003c").replace(/\u2028/gu, "\\u2028").replace(/\u2029/gu, "\\u2029");
}

export function buildDynamicTextAnimation(draft: DynamicTextDraft, template: DynamicTextTemplate, fps: number): string {
  const config = safeJson({
    cues: buildDynamicTextSchedule(draft, fps),
    duration: dynamicTextDuration(draft, fps),
    frameCount: Math.max(1, Math.round(dynamicTextDuration(draft, fps) * fps)),
    fps,
    maxLines: template.maxLines,
    activeEffect: template.activeEffect,
    enterEffect: template.enterEffect,
    accent: dynamicTextAccentColor(draft.accentColor, template),
    textColor: template.id === "advice-card" ? template.primaryColor : "#f8fafc",
  });
  return [
    "(()=>{",
    "const config=" + config + ";",
    "const clamp=(v,min=0,max=1)=>Math.min(max,Math.max(min,v));",
    "const root=document.querySelector('[data-composition-id=\"dynamic-text\"]');",
    "const line=root.querySelector('[data-dt-line]'),words=[...root.querySelectorAll('.dt-word')];",
    "const progressBar=root.querySelector('[data-dt-progress]'),counter=root.querySelector('[data-dt-current]');",
    "const advice=root.querySelector('[data-dt-advice-index]'),keyword=root.querySelector('[data-dt-keyword]'),shine=root.querySelector('[data-dt-shine]');",
    "const timeline=gsap.timeline({paused:true}),state={time:0};",
    "function spring(frame,delay){const t=Math.max(0,frame-delay)/config.fps,stiffness=150,mass=.7,damping=18;",
    "const omega=Math.sqrt(stiffness/mass),zeta=damping/(2*Math.sqrt(stiffness*mass)),damped=omega*Math.sqrt(Math.max(.001,1-zeta*zeta));",
    "return clamp(1-Math.exp(-zeta*omega*t)*(Math.cos(damped*t)+(zeta*omega/damped)*Math.sin(damped*t)),0,1.08);}",
    "function update(seconds){const frame=Math.max(0,Math.min(config.frameCount-1,Math.round(seconds*config.fps)));",
    "const elapsedUs=Math.round(frame/config.fps*1000000);",
    "let active=config.cues.findIndex(c=>elapsedUs>=Math.round(c.startFrame/config.fps*1000000)&&elapsedUs<Math.round(c.endFrame/config.fps*1000000));",
    "if(active<0)active=Math.max(0,config.cues.length-1);",
    "const cue=config.cues[active]||{emphasis:false},entry=spring(frame,active*.5),progress=clamp(frame/Math.max(1,config.frameCount-1)),pulse=1+Math.sin(frame/8)*.025;",
    "const transform=config.enterEffect==='slide-left'?'translateX('+((1-entry)*100)+'px)':config.enterEffect==='fade-up'||config.enterEffect==='card'?'translateY('+((1-entry)*48)+'px)':'scale('+(0.86+entry*.14)+')';",
    "const start=Math.max(0,active-(config.maxLines===1?2:3)),end=Math.min(words.length,active+(config.maxLines===1?3:4));",
    "words.forEach((word,index)=>{const visible=index>=start&&index<end,isActive=index===active,important=word.dataset.emphasis==='true'||isActive;",
    "word.hidden=!visible;word.style.color=important?config.accent:config.textColor;word.style.opacity=isActive?'1':'.72';",
    "word.style.transform=isActive&&config.activeEffect==='keyword-punch'?'scale(1.08)':'scale(1)';",
    "word.style.textShadow=isActive?'0 0 24px '+config.accent+'99':'0 3px 12px rgba(0,0,0,.45)';});",
    "counter.textContent=String(active+1).padStart(3,'0');if(advice)advice.textContent=String(active+1).padStart(2,'0');",
    "line.style.transform=config.activeEffect==='cta-pulse'?transform+' scale('+pulse+')':transform;",
    "if(keyword)keyword.style.opacity=cue.emphasis?'1':'0';if(progressBar)progressBar.style.transform='scaleX('+progress+')';",
    "if(shine)shine.style.transform='translateX('+(progress*160-80)+'px)';}",
    "timeline.fromTo(state,{time:0},{time:config.duration,duration:config.duration,ease:'none',onUpdate:()=>update(state.time)});",
    "window.__timelines=window.__timelines||{};window.__timelines['dynamic-text']=timeline;",
    "window.addEventListener('message',event=>{if(event.source!==window.parent||event.data?.type!=='track-hyperframes-seek'||event.data?.compositionId!=='dynamic-text')return;timeline.pause().time(clamp(Number(event.data.seconds)||0,0,config.duration),false);});",
    "update(0);timeline.time(0);",
    "})();",
  ].join("\n");
}

export function buildDynamicTextAnimationFromProps(props: DynamicTextHyperFramesProps): string {
  return buildDynamicTextAnimation(props.draft, props.template, Math.max(1, props.fps || 30));
}
