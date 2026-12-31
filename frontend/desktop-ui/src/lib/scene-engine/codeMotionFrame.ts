/**
 * Animations `CodeMotionSpec` gelées, jouées image par image dans une iframe sans réseau ni horloge.
 * Les sources des moteurs (GSAP, Three.js…) viennent du job : Rust les a vérifiées par empreinte.
 */
import type { StageNode } from './domOverlayMarkup';

const PROTOCOL = 'track-content-code-motion-v1';
const TIMEOUT_MS = 30_000;

const SANDBOX_HTML = `<!doctype html><html lang="fr"><head><meta charset="UTF-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none';script-src 'unsafe-inline' data: blob:;style-src 'unsafe-inline';img-src data: blob:;font-src data:;connect-src 'none';media-src 'none';object-src 'none';frame-src 'none';worker-src 'none';form-action 'none';base-uri 'none'">
<style>html,body{margin:0;width:100%;height:100%;overflow:hidden;background:transparent}body{position:relative}#stage{position:absolute;inset:0;overflow:hidden}</style></head><body><div id="stage"></div>
<script>(function(){"use strict";
const post=(type,fields={})=>parent.postMessage({protocol:"track-content-code-motion-v1",type,...fields},"*");
let token="",requestId=0,spec=null,params={},initFn=null,renderAt=null,previousResult=null,stageInitialized=false,lastWidth=0,lastHeight=0,runtimeSource="",runtimeUrl="";
const stage=document.getElementById("stage");
const fixedDate=class extends Date{constructor(...args){super(...(args.length?args:[0]));}static now(){return 0;}};
globalThis.Date=fixedDate;Object.defineProperty(performance,"now",{configurable:true,value:()=>0});Object.defineProperty(performance,"timeOrigin",{configurable:true,value:0});Object.defineProperty(globalThis,"crypto",{configurable:true,value:undefined});
let randomState=0;const random=()=>{randomState=(randomState+0x6D2B79F5)|0;let t=randomState;t=Math.imul(t^(t>>>15),t|1);t^=t+Math.imul(t^(t>>>7),t|61);return ((t^(t>>>14))>>>0)/4294967296;};Math.random=random;
let nextIdleHandle=1;const idleHandles=new Map();const deferIdle=(callback)=>{const id=nextIdleHandle++;idleHandles.set(id,callback);return id;};const cancelIdle=(id)=>{idleHandles.delete(id);};globalThis.requestAnimationFrame=deferIdle;globalThis.cancelAnimationFrame=cancelIdle;globalThis.setTimeout=deferIdle;globalThis.setInterval=deferIdle;globalThis.clearTimeout=cancelIdle;globalThis.clearInterval=cancelIdle;
globalThis.TrackContentCodeMotion={get timeUs(){return currentTimeUs;},get durationUs(){return currentDurationUs;},get width(){return currentWidth;},get height(){return currentHeight;},get params(){return params;},get seed(){return currentSeed;},random};
let currentTimeUs=0,currentDurationUs=0,currentWidth=1,currentHeight=1,currentSeed=0;
const cleanup=()=>{try{if(typeof previousResult==="function")previousResult();else if(previousResult&&typeof previousResult.dispose==="function")previousResult.dispose();}finally{previousResult=null;}};
const installSource=()=>{
if(spec.engine==="html_css_animated"){stage.innerHTML=spec.entrySource;return;}
if(spec.engine==="motion_local"||spec.engine==="gsap_local"){const runtime=document.createElement("script");runtime.textContent=runtimeSource;document.head.appendChild(runtime);if(spec.engine==="gsap_local"&&globalThis.gsap){globalThis.gsap.ticker?.lagSmoothing?.(0);globalThis.gsap.globalTimeline?.pause?.(0);}const entry=document.createElement("script");entry.textContent=spec.entrySource;document.body.appendChild(entry);initFn=typeof globalThis.init==="function"?globalThis.init:null;renderAt=globalThis.renderAt;return;}
const entry=document.createElement("script");entry.type="module";entry.addEventListener("load",()=>{initFn=typeof globalThis.init==="function"?globalThis.init:null;renderAt=globalThis.renderAt;if(typeof renderAt!=="function"){post("error",{token,message:"renderAt na pas été exposé par le module Three.js."});return;}post("ready",{token});});entry.addEventListener("error",()=>post("error",{token,message:"Le module Three.js local na pas pu être chargé."}));entry.textContent="import * as THREE from " + JSON.stringify(runtimeUrl) + ";globalThis.THREE=THREE;" + spec.entrySource.replace(/\\bimport\\s+(?:\\*\\s+as\\s+[A-Za-z_$][\\w$]*|\\{[^}]*\\}|[A-Za-z_$][\\w$]*)\\s+from\\s+(["'])three\\1/gu,"") + ";globalThis.init=typeof init===\\"function\\"?init:globalThis.init;globalThis.renderAt=typeof renderAt===\\"function\\"?renderAt:globalThis.renderAt;";document.body.appendChild(entry);
};
const render=(message)=>{try{idleHandles.clear();currentTimeUs=message.timeUs;currentDurationUs=message.durationUs;currentWidth=message.width;currentHeight=message.height;currentSeed=message.seed;randomState=currentSeed|0;stage.style.width=currentWidth+"px";stage.style.height=currentHeight+"px";
if(spec.engine==="html_css_animated"){cleanup();stage.replaceChildren();stage.innerHTML=spec.entrySource;}
else if(initFn){if(!stageInitialized||lastWidth!==currentWidth||lastHeight!==currentHeight){cleanup();stage.replaceChildren();initFn(stage,currentWidth,currentHeight,params,currentSeed);stageInitialized=true;lastWidth=currentWidth;lastHeight=currentHeight;}}
else{cleanup();stage.replaceChildren();}
if(renderAt)previousResult=renderAt(currentTimeUs,currentDurationUs,currentWidth,currentHeight,params,currentSeed);
if(globalThis.gsap&&globalThis.gsap.globalTimeline){globalThis.gsap.globalTimeline.pause();globalThis.gsap.globalTimeline.time(currentTimeUs/1000000,false);}
for(const timeline of Object.values(globalThis.__timelines||{})){if(timeline&&typeof timeline.seek==="function"){if(typeof timeline.pause==="function")timeline.pause();timeline.seek(currentTimeUs/1000000);}}
for(const animation of document.getAnimations()){animation.pause();animation.currentTime=currentTimeUs/1000;}
post("rendered",{token,requestId:message.requestId});}catch(error){post("error",{token,requestId:message.requestId,message:error instanceof Error?error.message:"Rendu CodeMotion impossible."});}};
addEventListener("message",(event)=>{if(event.source!==parent||!event.data||event.data.protocol!=="track-content-code-motion-v1")return;const message=event.data;
if(message.type==="init"){token=message.token;spec=message.spec;params=message.params&&typeof message.params==="object"?message.params:{};runtimeUrl=message.runtimeDataUrl||"";try{installSource();if(spec.engine!=="three_local"){const validEntry=spec.engine==="html_css_animated"||typeof renderAt==="function"||(spec.engine==="gsap_local"&&typeof initFn==="function");if(!validEntry)throw new Error("renderAt na pas été exposé par la source CodeMotion.");post("ready",{token});}}catch(error){post("error",{token,message:error instanceof Error?error.message:"Initialisation CodeMotion impossible."});}return;}
if(message.type==="render"&&message.token===token)render(message);});
addEventListener("error",(event)=>{post("error",{token,message:String(event.message||"Erreur CodeMotion.").slice(0,500)});});
post("hello");})();</script></body></html>`;

interface FrameState {
  host: HTMLElement;
  frame: HTMLIFrameElement;
  token: string;
  requestId: number;
  ready: Promise<void>;
  waiting: Map<string, { resolve: () => void; reject: (error: Error) => void }>;
}

export class CodeMotionFrames {
  private states = new WeakMap<HTMLElement, FrameState>();
  private statesByToken = new Map<string, FrameState>();
  private listening = false;

  private readonly onWindowMessage = (event: MessageEvent): void => {
    const data = event.data as
      | { protocol?: string; type?: string; token?: string; requestId?: number; message?: string }
      | null;
    if (!data || data.protocol !== PROTOCOL || typeof data.token !== 'string') return;
    const state = this.statesByToken.get(data.token);
    if (!state || event.source !== state.frame.contentWindow) return;
    if (data.type === 'ready') state.waiting.get('ready')?.resolve();
    if (data.type === 'rendered') state.waiting.get(String(data.requestId))?.resolve();
    if (data.type === 'error') {
      const error = new Error(
        `Animation codée refusée : ${String(data.message ?? 'erreur inconnue').slice(0, 300)}`,
      );
      for (const pending of [...state.waiting.values()]) pending.reject(error);
    }
  };

  constructor(private readonly runtimes: Record<string, string>) {}

  private ensureMessageListener(): void {
    if (this.listening || typeof window === 'undefined') return;
    window.addEventListener('message', this.onWindowMessage);
    this.listening = true;
  }

  private detachMessageListenerIfIdle(): void {
    if (!this.listening || this.statesByToken.size > 0 || typeof window === 'undefined') return;
    window.removeEventListener('message', this.onWindowMessage);
    this.listening = false;
  }

  private wait(state: FrameState, key: string): Promise<void> {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(
        () => reject(new Error('Une animation codée n’a pas répondu en 30 secondes.')),
        TIMEOUT_MS,
      );
      const settle = (action: () => void) => () => {
        clearTimeout(timer);
        state.waiting.delete(key);
        action();
      };
      state.waiting.set(key, {
        resolve: settle(resolve),
        reject: (error) => settle(() => reject(error))(),
      });
    });
  }

  private open(host: HTMLElement, node: StageNode): FrameState {
    const known = this.states.get(host);
    if (known) return known;
    this.ensureMessageListener();
    const motion = node.codeMotion as NonNullable<StageNode['codeMotion']>;
    const source = this.runtimes[motion.spec.engine] ?? '';
    const frame = host.ownerDocument.createElement('iframe');
    frame.setAttribute('sandbox', 'allow-scripts');
    frame.setAttribute('aria-hidden', 'true');
    frame.style.cssText =
      'position:absolute;inset:0;width:100%;height:100%;border:0;background:transparent;pointer-events:none';
    const token = `${node.key}:${Math.random().toString(36).slice(2)}`;
    const state: FrameState = {
      host,
      frame,
      token,
      requestId: 0,
      ready: Promise.resolve(),
      waiting: new Map(),
    };
    state.ready = this.wait(state, 'ready');
    this.statesByToken.set(token, state);
    frame.addEventListener(
      'load',
      () => {
        const runtimeDataUrl =
          motion.spec.engine === 'three_local'
            ? `data:text/javascript;charset=utf-8,${encodeURIComponent(source)}`
            : '';
        frame.contentWindow?.postMessage(
          {
            protocol: PROTOCOL,
            type: 'init',
            token,
            spec: motion.spec,
            params: motion.params,
            runtimeSource: source,
            runtimeDataUrl,
          },
          '*',
        );
      },
      { once: true },
    );
    frame.srcdoc = SANDBOX_HTML;
    host.appendChild(frame);
    this.states.set(host, state);
    return state;
  }

  /** Ferme et libère l'iframe associée à un hôte DOM sans fuite de listener global. */
  close(host: HTMLElement): void {
    const state = this.states.get(host);
    if (!state) return;
    this.states.delete(host);
    this.statesByToken.delete(state.token);
    const error = new Error('Animation codée fermée.');
    for (const pending of [...state.waiting.values()]) pending.reject(error);
    state.waiting.clear();
    state.frame.remove();
    this.detachMessageListenerIfIdle();
  }

  /** Libère toutes les iframes actives et détache l'écouteur `window.message`. */
  dispose(): void {
    for (const state of [...this.statesByToken.values()]) {
      this.close(state.host);
    }
    this.detachMessageListenerIfIdle();
  }

  /** Dessine l’instant demandé et attend l’accusé de réception de l’iframe. */
  async render(host: HTMLElement, node: StageNode): Promise<void> {
    if (!node.codeMotion) return;
    const state = this.open(host, node);
    await state.ready;
    state.requestId += 1;
    const done = this.wait(state, String(state.requestId));
    state.frame.contentWindow?.postMessage(
      {
        protocol: PROTOCOL,
        type: 'render',
        token: state.token,
        requestId: state.requestId,
        timeUs: node.codeMotion.timeUs,
        durationUs: node.codeMotion.durationUs,
        width: Math.max(1, state.frame.offsetWidth),
        height: Math.max(1, state.frame.offsetHeight),
        seed: node.codeMotion.spec.deterministicSeed ?? 0,
      },
      '*',
    );
    await done;
  }
}
