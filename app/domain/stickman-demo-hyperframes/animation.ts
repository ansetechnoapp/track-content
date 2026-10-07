import { STICKMAN_DEMO_PARTICLES, STICKMAN_DEMO_SCENES } from "./data.ts";
import {
  stickmanClamp, stickmanFrameState, stickmanInterpolateKeyframes, stickmanLerp, stickmanPoint,
  stickmanPoseForScene, stickmanSpring,
} from "./timing.ts";
import { STICKMAN_DEMO_HYPERFRAMES } from "./types.ts";

function safeJson(value: unknown): string {
  return JSON.stringify(value).replace(/</gu, "\\u003c").replace(/\u2028/gu, "\\u2028").replace(/\u2029/gu, "\\u2029");
}

/** Embed the same pure timing helpers used by the TS preview in the browser runtime. */
export function buildStickmanDemoAnimation(): string {
  const helpers = [stickmanClamp, stickmanLerp, stickmanSpring, stickmanInterpolateKeyframes, stickmanPoint, stickmanPoseForScene, stickmanFrameState]
    .map((helper) => helper.toString()).join(";\n");
  const config = safeJson({ composition: STICKMAN_DEMO_HYPERFRAMES, scenes: STICKMAN_DEMO_SCENES, particles: STICKMAN_DEMO_PARTICLES });
  return `(()=>{
const cfg=${config};
const STICKMAN_DEMO_HYPERFRAMES=cfg.composition,STICKMAN_DEMO_SCENES=cfg.scenes,STICKMAN_DEMO_PARTICLES=cfg.particles;
${helpers}
const root=document.getElementById('stickman-stage');if(!root||!window.gsap)return;
const scenes=[...root.querySelectorAll('[data-scene]')],$=(node,selector)=>node&&node.querySelector(selector);
const set=(node,styles)=>{if(node)Object.assign(node.style,styles)},attr=(node,name,value)=>{if(node)node.setAttribute(name,String(value))};
const setLine=(node,a,b,color,width)=>{if(!node)return;attr(node,'x1',a.x);attr(node,'y1',a.y);attr(node,'x2',b.x);attr(node,'y2',b.y);attr(node,'stroke',color);attr(node,'stroke-width',width)};
const setCircle=(node,p,color)=>{if(!node)return;attr(node,'cx',p.x);attr(node,'cy',p.y);attr(node,'fill',color)};
const paintStickman=(node,pose,x,y,scale,accent,opacity)=>{
 if(!node)return;set(node,{left:x+'px',top:y+'px',opacity:String(opacity),transform:'translate(-50%,-50%) scale('+scale+') rotate('+pose.rotation+'deg)'});
 const white='#f8fafc',lines={leftUpper:[pose.shoulder,pose.elbowL,white,4.7],leftLower:[pose.elbowL,pose.handL,white,4.7],rightUpper:[pose.shoulder,pose.elbowR,white,4.7],rightLower:[pose.elbowR,pose.handR,white,4.7],leftThigh:[pose.hip,pose.kneeL,white,5],leftShin:[pose.kneeL,pose.ankleL,white,5],rightThigh:[pose.hip,pose.kneeR,white,5],rightShin:[pose.kneeR,pose.ankleR,white,5],body:[pose.neck,pose.hip,accent,6.2]};
 Object.entries(lines).forEach(([key,[a,b,stroke,width]])=>setLine($(node,'[data-limb="'+key+'"]'),a,b,stroke,width));
 const joints={handL:[pose.handL,accent],handR:[pose.handR,accent],elbowL:[pose.elbowL,white],elbowR:[pose.elbowR,white],kneeL:[pose.kneeL,white],kneeR:[pose.kneeR,white],ankleL:[pose.ankleL,white],ankleR:[pose.ankleR,white]};
 Object.entries(joints).forEach(([key,[pointValue,fill]])=>setCircle($(node,'[data-joint="'+key+'"]'),pointValue,fill));
 const head=$(node,'[data-head]');attr(head,'cx',pose.head.x);attr(head,'cy',pose.head.y);attr(head,'stroke',white);
 const leftFoot=$(node,'[data-foot="left"]'),rightFoot=$(node,'[data-foot="right"]');
 attr(leftFoot,'d','M'+(pose.ankleL.x-3)+' '+pose.ankleL.y+' q-4 4 -10 3');attr(leftFoot,'stroke',accent);attr(leftFoot,'stroke-width',3.2);
 attr(rightFoot,'d','M'+(pose.ankleR.x+3)+' '+pose.ankleR.y+' q4 4 10 3');attr(rightFoot,'stroke',accent);attr(rightFoot,'stroke-width',3.2);
 set($(node,'[data-eyes-sleep]'),{display:pose.expression==='sleep'?'block':'none'});set($(node,'[data-eyes-open]'),{display:pose.expression==='sleep'?'none':'block'});
 set($(node,'[data-mouth-shock]'),{display:pose.expression==='shock'?'block':'none'});set($(node,'[data-mouth-sleep]'),{display:pose.expression==='sleep'?'block':'none'});
 set($(node,'[data-mouth-smile]'),{display:['sleep','shock','laugh'].includes(pose.expression)?'none':'block'});set($(node,'[data-mouth-laugh]'),{display:pose.expression==='laugh'?'block':'none'});
};
const paint=(absoluteFrame)=>{
 const frame=stickmanClamp(absoluteFrame,0,STICKMAN_DEMO_HYPERFRAMES.frameCount-1),state=stickmanFrameState(frame),scene=scenes[state.sceneIndex];
 scenes.forEach((node,index)=>{node.style.display=index===state.sceneIndex?'block':'none'});if(!scene)return;
 const local=state.local,sceneIndex=state.sceneIndex,accent=state.scene.accent,duration=state.scene.end-state.scene.start,fps=STICKMAN_DEMO_HYPERFRAMES.fps;
 set($(scene,'[data-progress]'),{width:(stickmanClamp(frame/STICKMAN_DEMO_HYPERFRAMES.frameCount)*100)+'%'});
 set($(scene,'[data-backdrop]'),{background:'radial-gradient(circle at '+(35+Math.sin(frame/100)*14)+'% '+(22+Math.cos(frame/90)*8)+'%, '+state.scene.bg+' 0%, #080914 78%)'});
 set($(scene,'[data-grid]'),{transform:'translateY('+((frame%72)*.35)+'px)'});
 scene.querySelectorAll('[data-particle]').forEach(node=>{const p=STICKMAN_DEMO_PARTICLES[Number(node.dataset.particle)],phase=p.phase*Math.PI*2;set(node,{left:(p.x+Math.sin(frame/32+phase)*18)+'px',opacity:String(.15+.25*(.5+.5*Math.sin(frame/26+phase)))})});
 const speechIn=stickmanSpring(local*fps,fps,20,120,.55),fadeStart=Math.max(.1,duration-.45),fadeP=stickmanClamp((local-fadeStart)/(duration-fadeStart)),fadeEase=fadeP<.5?2*fadeP*fadeP:1-Math.pow(-2*fadeP+2,2)/2;
 set($(scene,'[data-speech]'),{transform:'translateY('+((1-speechIn)*34)+'px)',opacity:String(speechIn*(1-fadeEase))});
 if(sceneIndex===0)set($(scene,'[data-motivation]'),{width:(stickmanClamp(local/4.8)*100)+'%'});
 if(sceneIndex===1){scene.querySelectorAll('[data-streak]').forEach(node=>{const i=Number(node.dataset.streak);set(node,{left:(80+i*250)+'px',top:(780-i*26)+'px',opacity:String(.28+(.7+.3*Math.sin(local*Math.PI*4))*.2),transform:'translateX('+(Math.sin(local*7+i)*28)+'px) rotate('+(-7+i*3)+'deg)'})});set($(scene,'[data-plus]'),{transform:'scale('+(1+Math.sin(local*8)*.08)+') rotate(8deg)'})}
 if(sceneIndex===2){const pulse=.7+.3*Math.sin(local*Math.PI*4);set($(scene,'[data-pulse-circle]'),{opacity:String(.18+pulse*.12),transform:'scale('+(.85+pulse*.18)+')'});set($(scene,'[data-time-bar]'),{width:(stickmanClamp(local/7.5)*100)+'%'});set($(scene,'[data-play]'),{transform:'rotate('+(-10+Math.sin(frame/16)*3)+'deg)'})}
 if(sceneIndex===3){const pulse=.7+.3*Math.sin(local*Math.PI*4);set($(scene,'[data-clock]'),{transform:'rotate('+(Math.sin(frame/22)*2)+'deg)'});set($(scene,'[data-clock-minute]'),{transform:'rotate('+(((frame/fps/60)%60)*6)+'deg)'});set($(scene,'[data-clock-second]'),{transform:'rotate('+(((frame/fps)%60)*6)+'deg)'});scene.querySelectorAll('[data-sleep-z]').forEach(node=>{const i=Number(node.dataset.sleepZ);set(node,{left:(545+i*48)+'px',top:(640-i*62+Math.sin(local*3+i)*10)+'px',fontSize:(34+i*8)+'px',opacity:String(.35+i*.16)})});const bpm=$(scene,'[data-bpm]');if(bpm)bpm.textContent=String(Math.round(50+pulse*8))}
 if(sceneIndex===4){scene.querySelectorAll('[data-dream-z]').forEach(node=>{const i=Number(node.dataset.dreamZ);set(node,{left:(110+i*330+Math.sin(frame/18+i)*16)+'px',top:(410+(i%2)*100)+'px',transform:'scale('+(1+Math.sin(frame/15+i)*.06)+')'})});scene.querySelectorAll('[data-dream-streak]').forEach(node=>{const i=Number(node.dataset.dreamStreak);set(node,{left:(110+i*190)+'px',top:(875+(i%2)*38)+'px',transform:'translateX('+(Math.sin(local*8+i)*38)+'px) skewX(-24deg)'})});set($(scene,'[data-woohoo]'),{transform:'rotate('+(Math.sin(local*5)*4)+'deg)'})}
 if(sceneIndex===5)scene.querySelectorAll('[data-tick]').forEach(node=>{const i=Number(node.dataset.tick),angle=i*Math.PI/3,radius=160+(.7+.3*Math.sin(local*Math.PI*4))*30;set(node,{left:(540+Math.cos(angle)*radius)+'px',top:(960+Math.sin(angle)*radius)+'px',transform:'rotate('+(i*60)+'deg)'})});
 if(sceneIndex===6){set($(scene,'.mission'),{transform:'rotate('+(-8+Math.sin(frame/10)*4)+'deg)'});scene.querySelectorAll('[data-paper]').forEach(node=>{const i=Number(node.dataset.paper),angle=-32+i*13,distance=35+stickmanClamp((frame-1500)/50)*(80+i*12),left=540+Math.cos(angle*Math.PI/180)*distance*2.3,top=980+Math.sin(angle*Math.PI/180)*distance;set(node,{left:left+'px',top:top+'px',opacity:String(stickmanClamp((frame-1470)/26)),background:i%2?'#fff7d6':'#d9f7ff',transform:'translate(-50%,-50%) rotate('+(angle+Math.sin(frame/7+i)*12)+'deg)'})})}
 if(sceneIndex<7)paintStickman($(scene,'[data-stickman="main-'+sceneIndex+'"]'),state.pose,state.characterX,state.characterY,state.characterScale,accent,1);
 if(sceneIndex===4){paintStickman($(scene,'[data-stickman="dream-left"]'),stickmanPoseForScene(4,local+1,frame+10),260,1015,.55,accent,.25);paintStickman($(scene,'[data-stickman="dream-right"]'),stickmanPoseForScene(4,local+2,frame+20),820,1015,.55,accent,.25)}
 const steam=$(scene,'[data-steam]');if(steam)attr(steam,'d','M766 205 Q774 '+(190+Math.sin(frame/12)*4)+' 782 205');
};
const cursor={frame:0},timeline=gsap.timeline({paused:true});
timeline.to(cursor,{frame:STICKMAN_DEMO_HYPERFRAMES.frameCount,duration:STICKMAN_DEMO_HYPERFRAMES.durationSeconds,ease:'none',onUpdate:()=>paint(cursor.frame)},0);
window.__timelines=window.__timelines||{};window.__timelines[STICKMAN_DEMO_HYPERFRAMES.compositionId]=timeline;paint(0);timeline.seek(0);
})();`;
}
