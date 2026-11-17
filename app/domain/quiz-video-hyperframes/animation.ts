import type { QuizVideoDraft, QuizVideoTemplate } from "../quiz-video.ts";
import { quizVideoTiming } from "./timing.ts";

function safeJson(value: unknown): string {
  return JSON.stringify(value).replace(/</gu, "\\u003c").replace(/\u2028/gu, "\\u2028").replace(/\u2029/gu, "\\u2029");
}

export function buildQuizVideoAnimation(draft: QuizVideoDraft, template: QuizVideoTemplate, fps = 30): string {
  const config = safeJson({ timing: quizVideoTiming(draft.durationSeconds, fps), variant: template.animationVariant, accent: template.accentColor, secondary: template.secondaryColor, correctIndex: draft.correctIndex });
  return [
    "(()=>{",
    "const config=" + config + ",t=config.timing,clamp=(v,min=0,max=1)=>Math.min(max,Math.max(min,v));",
    "const ease=(time,start,end)=>{const raw=clamp((time-start)/Math.max(.001,end-start));return 1-Math.pow(1-raw,3);};",
    "const root=document.querySelector('[data-composition-id=\"quiz-video\"]');",
    "const header=root.querySelector('[data-qvh-header]'),question=root.querySelector('[data-qvh-question]'),flagWrap=root.querySelector('[data-qvh-flag-wrap]'),flag=root.querySelector('[data-qvh-flag]');",
    "const outline=root.querySelector('[data-qvh-reveal-outline]'),instruction=root.querySelector('[data-qvh-instruction]'),optionsWrap=root.querySelector('[data-qvh-options]');",
    "const timer=root.querySelector('[data-qvh-timer]'),timerFill=root.querySelector('[data-qvh-timer-fill]'),countdown=root.querySelector('[data-qvh-countdown]');",
    "const waitCard=root.querySelector('[data-qvh-wait-card]'),answerCard=root.querySelector('[data-qvh-answer-card]'),explanation=root.querySelector('[data-qvh-explanation]');",
    "const cta=root.querySelector('[data-qvh-cta]'),progress=root.querySelector('[data-qvh-progress]'),grid=root.querySelector('[data-qvh-grid]');",
    "const choices=[...root.querySelectorAll('[data-choice-index]')],timeline=gsap.timeline({paused:true}),state={time:0};",
    "function spring(frame,delay){const seconds=Math.max(0,frame-delay)/t.fps,stiffness=145,mass=.8,damping=15,omega=Math.sqrt(stiffness/mass),zeta=damping/(2*Math.sqrt(stiffness*mass)),damped=omega*Math.sqrt(Math.max(.001,1-zeta*zeta));return clamp(1-Math.exp(-zeta*omega*seconds)*(Math.cos(damped*seconds)+(zeta*omega/damped)*Math.sin(damped*seconds)),0,1.08);}",
    "function update(seconds){const frame=Math.max(0,Math.min(t.frameCount-1,Math.round(seconds*t.fps))),time=frame/t.fps;",
    "const intro=ease(time,t.introStart,t.introEnd),flagIn=ease(time,t.flagStart,t.flagEnd),options=ease(time,t.optionsStart,t.optionsEnd),reveal=ease(time,t.revealStart,t.revealEnd),explanationIn=ease(time,t.explanationStart,t.explanationEnd),ctaIn=ease(time,t.ctaStart,t.ctaEnd);",
    "const timerProgress=clamp((time-t.timerStart)/Math.max(.001,t.revealStart-t.timerStart)),count=Math.max(1,Math.min(3,3-Math.floor(timerProgress*3))),answerSpring=spring(frame,Math.round(t.fps*(t.revealStart+.05)));",
    "const optionsVisible=Math.max(options,reveal),bottomVisible=Math.max(options,reveal,explanationIn,ctaIn),revealShown=reveal>.05;",
    "header.style.opacity=String(intro);header.style.transform='translateY('+((1-intro)*-18)+'px)';",
    "question.style.opacity=String(intro);question.style.transform='translateY('+((1-intro)*28)+'px)';",
    "flagWrap.style.opacity=String(flagIn);flagWrap.style.transform='translateY('+((1-flagIn)*24)+'px)';flag.style.transform='scale('+(0.96+reveal*.04)+')';",
    "outline.style.opacity=reveal>.15?String(reveal):'0';instruction.style.opacity=String(Math.min(1,options*1.4));",
    "optionsWrap.style.opacity=String(optionsVisible);timer.style.opacity=String(Math.max(options,1-reveal));timerFill.style.width=((1-timerProgress)*100)+'%';countdown.textContent=reveal>.05?'RÉPONSE':'0'+count;",
    "choices.forEach((card,index)=>{const delay=index*.1,local=clamp((options-delay)/Math.max(.01,1-delay)),correct=index===config.correctIndex,revealed=reveal>.1;",
    "const status=revealed?(correct?'correct':'wrong'):'neutral';let transform;",
    "if(config.variant==='scanner-reveal')transform='translateX('+((1-local)*42)+'px)';else if(config.variant==='score-punch')transform='translateY('+((1-local)*30)+'px) scale('+(0.96+local*.04)+')';else transform='translateY('+((1-local)*26)+'px) scale('+(0.96+local*.04)+')';",
    "const opacity=status==='wrong'?.52*local:local,border=status==='correct'?'#48d597':status==='wrong'?'#ff6f6866':'#f7fbff25',fill=status==='correct'?'#48d5971c':status==='wrong'?'#ff6f680a':'#101d2f';",
    "card.style.opacity=String(opacity);card.style.transform=transform;card.style.borderColor=border;card.style.background=fill;card.style.boxShadow=status==='correct'?'0 0 0 7px #48d59716,0 14px 28px #48d59717':'0 10px 24px rgba(0,0,0,.12)';",
    "const letter=card.querySelector('.qvh-choice-letter'),check=card.querySelector('.qvh-choice-check');letter.style.background=status==='correct'?'#48d597':status==='wrong'?'#ff6f6888':'#14263a';letter.style.color=status==='correct'?'#08111f':'#f7fbff';check.textContent=status==='correct'?'✓':'';",
    "});",
    "waitCard.style.display=revealShown?'none':'flex';answerCard.style.display=revealShown?'block':'none';waitCard.style.opacity=String(bottomVisible*(revealShown?0:1));waitCard.style.transform='translateY('+((1-bottomVisible)*24)+'px)';",
    "answerCard.style.opacity=String(bottomVisible*(revealShown?Math.max(reveal,explanationIn):0));answerCard.style.transform='translateY('+((1-bottomVisible)*24)+'px)';",
    "explanation.style.transform='scale('+(0.97+answerSpring*.03)+')';cta.style.opacity=String(Math.max(ctaIn,reveal));progress.style.width=(frame/Math.max(1,t.frameCount-1)*100)+'%';",
    "grid.style.transform='translate(' + ((1-intro)*12) + 'px,' + ((1-intro)*-12) + 'px)';",
    "}",
    "timeline.fromTo(state,{time:0},{time:t.duration,duration:t.duration,ease:'none',onUpdate:()=>update(state.time)});",
    "window.__timelines=window.__timelines||{};window.__timelines['quiz-video']=timeline;",
    "window.addEventListener('message',event=>{if(event.source!==window.parent||event.data?.type!=='track-hyperframes-seek'||event.data?.compositionId!=='quiz-video')return;timeline.pause().time(clamp(Number(event.data.seconds)||0,0,t.duration),false);});",
    "update(0);timeline.time(0);",
    "})();",
  ].join("\n");
}
