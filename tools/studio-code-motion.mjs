import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const RUNTIME_ROOT = path.join(ROOT, "native/track-content-desktop/resources/motion-runtimes");
const MAX_SOURCE_BYTES = 64 * 1024;
const FRAME_TIMEOUT_MS = 30_000;
const RUNTIMES = Object.freeze({
  html_css_animated: Object.freeze({
    version: "html-css-1",
    sha256: "ae9565ca307e03c210be8d992319dfa2b073695a52097a14b64580827b12d5ee",
    file: "html-css-1/runtime.js",
  }),
  motion_local: Object.freeze({
    version: "motion-timeline-1",
    sha256: "55d3ce2f02052ee18493d789a7fb4f3e2da57f6297b5c418278e4b8a757f94eb",
    file: "motion-timeline-1/runtime.js",
  }),
  gsap_local: Object.freeze({
    version: "gsap-3.14.2",
    sha256: "c174bfce53a729418d57a8ad8625e7247c793a22fef8e2851e3cfa3de9cd8280",
    file: "gsap-3.14.2/gsap.min.js",
  }),
  three_local: Object.freeze({
    version: "three-0.180.0",
    sha256: "e2b5ee6bccd38fd6d8a2428546b83c5f2426d84b152ef82be8055556e3b40eb6",
    file: "three-0.180.0/three.module.min.js",
  }),
});
const loadedRuntimes = new Map();

function fail(message) {
  throw new Error(message);
}

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

export function normalizeCodeMotionSpec(value) {
  if (!value || typeof value !== "object" || Array.isArray(value)) fail("Le CodeMotionSpec doit être un objet.");
  const allowed = new Set(["engine", "entrySource", "runtimeVersion", "runtimeSha256", "deterministicSeed", "badgeLabel"]);
  if (Object.keys(value).some((key) => !allowed.has(key))) fail("Le CodeMotionSpec contient un champ inconnu.");
  const engine = value.engine;
  if (!Object.hasOwn(RUNTIMES, engine)) fail("Le moteur CodeMotion n’est pas pris en charge.");
  if (typeof value.entrySource !== "string" || !value.entrySource.trim()
    || Buffer.byteLength(value.entrySource, "utf8") > MAX_SOURCE_BYTES) {
    fail("La source CodeMotion doit contenir de 1 à 65536 octets.");
  }
  if (Array.from(value.entrySource).some((character) => {
    const code = character.codePointAt(0);
    return code <= 8 || code === 11 || code === 12 || (code >= 14 && code <= 31) || code === 127;
  })) {
    fail("La source CodeMotion contient des caractères de contrôle interdits.");
  }
  const runtime = RUNTIMES[engine];
  const runtimeVersion = value.runtimeVersion === undefined || String(value.runtimeVersion).trim() === ""
    ? runtime.version
    : value.runtimeVersion;
  const runtimeSha256 = value.runtimeSha256 === undefined || String(value.runtimeSha256).trim() === ""
    ? runtime.sha256
    : value.runtimeSha256;
  if (typeof runtimeVersion !== "string" || runtimeVersion.length < 1 || runtimeVersion.length > 64) {
    fail("La version du runtime CodeMotion est invalide.");
  }
  if (typeof runtimeSha256 !== "string" || !/^[0-9a-f]{64}$/iu.test(runtimeSha256)) {
    fail("L’empreinte du runtime CodeMotion est invalide.");
  }
  if (value.deterministicSeed !== undefined
    && (!Number.isSafeInteger(value.deterministicSeed) || value.deterministicSeed < 0)) {
    fail("La graine déterministe CodeMotion est invalide.");
  }
  if (value.badgeLabel !== undefined
    && (typeof value.badgeLabel !== "string" || !value.badgeLabel.trim() || value.badgeLabel.length > 120)) {
    fail("Le libellé du cartouche CodeMotion est invalide.");
  }
  if (runtimeVersion !== runtime.version || runtimeSha256.toLowerCase() !== runtime.sha256) {
    fail("Le runtime CodeMotion déclaré ne correspond pas au bundle local autorisé.");
  }
  const compact = value.entrySource.toLowerCase().replace(/\s+/gu, "");
  const forbidden = [
    "http:", "https:", "ws:", "wss:", "://", "\"//", "'//", "`//", "(//", "src=//", "href=//",
    "fetch(", "xmlhttprequest", "websocket",
    "eventsource", "sendbeacon", "math.random(", "date.now(", "performance.now(",
    "timeorigin", "crypto.", "randomuuid", "getrandomvalues",
    "requestanimationframe(", "settimeout(", "setinterval(", "import(", "eval(",
    "newfunction(", "@import", "document.cookie", "localstorage",
    "indexeddb", "window.parent", "window.top", "window.opener", "<iframe",
    "<object", "<embed", "<link", "<meta",
  ];
  if (forbidden.some((token) => compact.includes(token))) fail("La source CodeMotion utilise un accès réseau, une horloge ou une API interdite.");
  for (let idx = compact.indexOf("url("); idx !== -1; idx = compact.indexOf("url(", idx + 4)) {
    const after = compact.slice(idx + 4).replace(/^["']+/u, "");
    if (!after.startsWith("#")) fail("La source CodeMotion n’autorise url(...) que pour les références SVG locales (#id).");
  }
  if (engine === "html_css_animated" && compact.includes("<script")) {
    fail("Le moteur HTML/CSS CodeMotion n’accepte pas de script dans la source.");
  }
  if (engine === "gsap_local") {
    if (!compact.includes("renderat") && !compact.includes("init")) {
      fail("La source gsap_local doit exposer init(stage, width, height, params, seed) ou renderAt(timeUs, durationUs, width, height, params, seed).");
    }
  } else if (engine !== "html_css_animated" && !compact.includes("renderat")) {
    fail("La source CodeMotion doit exposer renderAt(timeUs, durationUs, width, height, params, seed).");
  }
  if (engine === "three_local") {
    const staticImport = /\bimport\s+\*\s+as\s+[A-Za-z_$][\w$]*\s+from\s+(["'])three\1/gu;
    const staticImports = [...value.entrySource.matchAll(staticImport)];
    const remainder = value.entrySource.replace(staticImport, "");
    if (staticImports.length > 16 || /\bimport\b|\bexport\s+[^;]*\bfrom\b/iu.test(remainder)) {
      fail("Seul un import statique local du bundle three est autorisé.");
    }
  } else if (/\bimport\b/iu.test(value.entrySource)) {
    fail("Les imports statiques ne sont pas autorisés pour ce moteur CodeMotion.");
  }
  return {
    engine,
    entrySource: value.entrySource,
    runtimeVersion,
    runtimeSha256: runtimeSha256.toLowerCase(),
    deterministicSeed: value.deterministicSeed ?? 0,
    ...(value.badgeLabel === undefined ? {} : { badgeLabel: value.badgeLabel }),
  };
}

export function codeMotionRuntimeSource(spec) {
  const normalized = normalizeCodeMotionSpec(spec);
  const runtime = RUNTIMES[normalized.engine];
  if (!loadedRuntimes.has(normalized.engine)) {
    const bytes = readFileSync(path.join(RUNTIME_ROOT, runtime.file));
    if (sha256(bytes) !== runtime.sha256) fail("L’intégrité du bundle CodeMotion local est invalide.");
    loadedRuntimes.set(normalized.engine, bytes.toString("utf8"));
  }
  return loadedRuntimes.get(normalized.engine);
}

export function codeMotionRuntimesForLayers(layers) {
  const sources = Object.create(null);
  for (const layer of layers) {
    if (!layer.codeMotion) continue;
    const spec = normalizeCodeMotionSpec(layer.codeMotion);
    if (!Object.hasOwn(sources, spec.engine)) sources[spec.engine] = codeMotionRuntimeSource(spec);
  }
  return sources;
}

export function codeMotionFrameMarkup(id) {
  const layerId = String(id).replace(/[&<>"']/gu, (character) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;",
  })[character]);
  return '<iframe data-code-motion-frame="" data-code-motion-layer="' + layerId + '" sandbox="allow-scripts" referrerpolicy="no-referrer" title="Motion déterministe" aria-hidden="true" style="position:absolute;inset:0;display:block;width:100%;height:100%;border:0;background:transparent;pointer-events:none"></iframe>';
}

export function codeMotionRuntimeDataUrl(spec) {
  const source = codeMotionRuntimeSource(spec);
  return "data:text/javascript;base64," + Buffer.from(source, "utf8").toString("base64");
}

export function buildCodeMotionSandboxHtml() {
  const csp = "default-src 'none';script-src 'unsafe-inline' data: blob:;style-src 'unsafe-inline';img-src data: blob:;font-src data:;connect-src 'none';media-src 'none';object-src 'none';frame-src 'none';worker-src 'none';form-action 'none';base-uri 'none'";
  return '<!doctype html><html lang="fr"><head><meta charset="UTF-8"><meta http-equiv="Content-Security-Policy" content="' + csp + '">'
    + '<style>html,body{margin:0;width:100%;height:100%;overflow:hidden;background:transparent}body{position:relative}#stage{position:absolute;inset:0;overflow:hidden}</style></head><body><div id="stage"></div>'
    + '<script>(function(){"use strict";'
    + 'const post=(type,fields={})=>parent.postMessage({protocol:"track-content-code-motion-v1",type,...fields},"*");'
    + 'let token="",requestId=0,spec=null,params={},initFn=null,renderAt=null,previousResult=null,stageInitialized=false,lastWidth=0,lastHeight=0,runtimeSource="",runtimeUrl="";'
    + 'const stage=document.getElementById("stage");'
    + 'const fixedDate=class extends Date{constructor(...args){super(...(args.length?args:[0]));}static now(){return 0;}};'
    + 'globalThis.Date=fixedDate;Object.defineProperty(performance,"now",{configurable:true,value:()=>0});Object.defineProperty(performance,"timeOrigin",{configurable:true,value:0});Object.defineProperty(globalThis,"crypto",{configurable:true,value:undefined});'
    + 'let randomState=0;const random=()=>{randomState=(randomState+0x6D2B79F5)|0;let t=randomState;t=Math.imul(t^(t>>>15),t|1);t^=t+Math.imul(t^(t>>>7),t|61);return ((t^(t>>>14))>>>0)/4294967296;};Math.random=random;'
    + 'let nextIdleHandle=1;const idleHandles=new Map();const deferIdle=(callback)=>{const id=nextIdleHandle++;idleHandles.set(id,callback);return id;};const cancelIdle=(id)=>{idleHandles.delete(id);};globalThis.requestAnimationFrame=deferIdle;globalThis.cancelAnimationFrame=cancelIdle;globalThis.setTimeout=deferIdle;globalThis.setInterval=deferIdle;globalThis.clearTimeout=cancelIdle;globalThis.clearInterval=cancelIdle;'
    + 'globalThis.TrackContentCodeMotion={get timeUs(){return currentTimeUs;},get durationUs(){return currentDurationUs;},get width(){return currentWidth;},get height(){return currentHeight;},get params(){return params;},get seed(){return currentSeed;},random};'
    + 'let currentTimeUs=0,currentDurationUs=0,currentWidth=1,currentHeight=1,currentSeed=0;'
    + 'const cleanup=()=>{try{if(typeof previousResult==="function")previousResult();else if(previousResult&&typeof previousResult.dispose==="function")previousResult.dispose();}finally{previousResult=null;}};'
    + 'const installSource=()=>{'
    + 'if(spec.engine==="html_css_animated"){stage.innerHTML=spec.entrySource;return;}'
    + 'if(spec.engine==="motion_local"||spec.engine==="gsap_local"){const runtime=document.createElement("script");runtime.textContent=runtimeSource;document.head.appendChild(runtime);if(spec.engine==="gsap_local"&&globalThis.gsap){globalThis.gsap.ticker?.lagSmoothing?.(0);globalThis.gsap.globalTimeline?.pause?.(0);}const entry=document.createElement("script");entry.textContent=spec.entrySource;document.body.appendChild(entry);initFn=typeof globalThis.init==="function"?globalThis.init:null;renderAt=globalThis.renderAt;return;}'
    + 'const entry=document.createElement("script");entry.type="module";entry.addEventListener("load",()=>{initFn=typeof globalThis.init==="function"?globalThis.init:null;renderAt=globalThis.renderAt;if(typeof renderAt!=="function"){post("error",{token,message:"renderAt na pas été exposé par le module Three.js."});return;}post("ready",{token});});entry.addEventListener("error",()=>post("error",{token,message:"Le module Three.js local na pas pu être chargé."}));entry.textContent="import * as THREE from " + JSON.stringify(runtimeUrl) + ";globalThis.THREE=THREE;" + spec.entrySource.replace(/\\bimport\\s+(?:\\*\\s+as\\s+[A-Za-z_$][\\w$]*|\\{[^}]*\\}|[A-Za-z_$][\\w$]*)\\s+from\\s+(["\'])three\\1/gu,"") + ";globalThis.init=typeof init===\\"function\\"?init:globalThis.init;globalThis.renderAt=typeof renderAt===\\"function\\"?renderAt:globalThis.renderAt;";document.body.appendChild(entry);'
    + '};'
    + 'const render=(message)=>{try{idleHandles.clear();currentTimeUs=message.timeUs;currentDurationUs=message.durationUs;currentWidth=message.width;currentHeight=message.height;currentSeed=message.seed;randomState=currentSeed|0;stage.style.width=currentWidth+"px";stage.style.height=currentHeight+"px";'
    + 'if(spec.engine==="html_css_animated"){cleanup();stage.replaceChildren();stage.innerHTML=spec.entrySource;}'
    + 'else if(initFn){if(!stageInitialized||lastWidth!==currentWidth||lastHeight!==currentHeight){cleanup();stage.replaceChildren();initFn(stage,currentWidth,currentHeight,params,currentSeed);stageInitialized=true;lastWidth=currentWidth;lastHeight=currentHeight;}}'
    + 'else{cleanup();stage.replaceChildren();}'
    + 'if(renderAt)previousResult=renderAt(currentTimeUs,currentDurationUs,currentWidth,currentHeight,params,currentSeed);'
    + 'if(globalThis.gsap&&globalThis.gsap.globalTimeline){globalThis.gsap.globalTimeline.pause();globalThis.gsap.globalTimeline.time(currentTimeUs/1000000,false);}'
    + 'for(const timeline of Object.values(globalThis.__timelines||{})){if(timeline&&typeof timeline.seek==="function"){if(typeof timeline.pause==="function")timeline.pause();timeline.seek(currentTimeUs/1000000);}}'
    + 'for(const animation of document.getAnimations()){animation.pause();animation.currentTime=currentTimeUs/1000;}'
    + 'post("rendered",{token,requestId:message.requestId});}catch(error){post("error",{token,requestId:message.requestId,message:error instanceof Error?error.message:"Rendu CodeMotion impossible."});}};'
    + 'addEventListener("message",(event)=>{if(event.source!==parent||!event.data||event.data.protocol!=="track-content-code-motion-v1")return;const message=event.data;'
    + 'if(message.type==="init"){token=message.token;spec=message.spec;params=message.params&&typeof message.params==="object"?message.params:{};runtimeUrl=message.runtimeDataUrl||"";try{installSource();if(spec.engine!=="three_local"){const validEntry=spec.engine==="html_css_animated"||typeof renderAt==="function"||(spec.engine==="gsap_local"&&typeof initFn==="function");if(!validEntry)throw new Error("renderAt na pas été exposé par la source CodeMotion.");post("ready",{token});}}catch(error){post("error",{token,message:error instanceof Error?error.message:"Initialisation CodeMotion impossible."});}return;}'
    + 'if(message.type==="render"&&message.token===token)render(message);});'
    + 'addEventListener("error",(event)=>{post("error",{token,message:String(event.message||"Erreur CodeMotion.").slice(0,500)});});'
    + 'post("hello");})();</script></body></html>';
}

function safeJson(value) {
  return JSON.stringify(value).replace(/</gu, "\\u003c").replace(/\u2028/gu, "\\u2028").replace(/\u2029/gu, "\\u2029");
}

export function installCodeMotionBridge(layers, runtimes, runtimeUrls, sandboxHtml) {
  const states = new Map();
  const pending = new Map();
  let originalWait = null;
  const failState = (state, message) => {
    state.error = message;
    clearTimeout(state.timeout);
    state.rejectReady?.(new Error(message));
    for (const reject of state.frameRejecters.splice(0)) reject(new Error(message));
    state.resolveReady = state.rejectReady = null;
  };
  const settleFrame = (state) => {
    if (!state.frameResolvers.length) return;
    const resolvers = state.frameResolvers.splice(0);
    state.frameRejecters = [];
    clearTimeout(state.timeout);
    requestAnimationFrame(() => requestAnimationFrame(() => {
      pending.delete(state.layer.clipId);
      for (const resolve of resolvers) resolve();
    }));
  };
  const sendFrame = (state) => {
    if (!state.initialized || state.error || state.frameRequest === null) return;
    const message = state.frameRequest;
    state.frame.contentWindow.postMessage({ protocol: "track-content-code-motion-v1", type: "render", token: state.token, requestId: state.requestId, timeUs: message.timeUs, durationUs: message.durationUs, width: message.width, height: message.height, seed: state.layer.codeMotion.deterministicSeed }, "*");
  };
  const requestFrame = (state, timeUs, durationUs) => {
    if (state.error) throw new Error(state.error);
    const width = Math.max(1, state.frame.offsetWidth);
    const height = Math.max(1, state.frame.offsetHeight);
    if (!Number.isSafeInteger(timeUs) || !Number.isSafeInteger(durationUs) || durationUs <= 0
      || !Number.isSafeInteger(width) || !Number.isSafeInteger(height) || width > 8192 || height > 8192) {
      failState(state, "Le temps ou les dimensions de la frame CodeMotion sont invalides.");
      throw new Error(state.error);
    }
    if (state.frameRequest && state.frameRequest.timeUs === timeUs
      && state.frameRequest.durationUs === durationUs
      && state.frameRequest.width === width && state.frameRequest.height === height && state.frameResolvers.length) {
      return pending.get(state.layer.clipId);
    }
    state.requestId += 1;
    const promise = new Promise((resolve, reject) => {
      state.frameResolvers.push(resolve);
      state.frameRejecters.push(reject);
    });
    state.frameRequest = { timeUs, durationUs, width, height };
    pending.set(state.layer.clipId, promise);
    clearTimeout(state.timeout);
    state.timeout = setTimeout(() => failState(state, "La frame CodeMotion na pas répondu dans le délai imparti."), FRAME_TIMEOUT_MS);
    if (!state.initialized) {
      state.ready.then(() => sendFrame(state)).catch(() => {});
    } else sendFrame(state);
    return promise;
  };
  for (const layer of layers) {
    if (!layer.codeMotion) continue;
    const node = document.getElementById(layer.clipId);
    const frame = node?.querySelector("[data-code-motion-frame]");
    if (!frame) throw new Error("La frame sandboxée CodeMotion est absente.");
    const state = {
      layer, frame, token: "", requestId: 0, initialized: false, frameRequest: null,
      ready: null, resolveReady: null, rejectReady: null, frameResolvers: [], frameRejecters: [],
      timeout: null, error: null,
    };
    state.ready = new Promise((resolve, reject) => {
      state.resolveReady = resolve;
      state.rejectReady = reject;
    });
    state.token = Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) => byte.toString(16).padStart(2, "0")).join("");
    states.set(layer.clipId, state);
    frame.srcdoc = sandboxHtml;
    frame.addEventListener("load", () => {
      if (state.initialized || state.error) return;
      frame.contentWindow.postMessage({ protocol: "track-content-code-motion-v1", type: "init", token: state.token, spec: layer.codeMotion, params: layer.codeMotionParams || {}, runtimeSource: runtimes[layer.codeMotion.engine] || "", runtimeDataUrl: runtimeUrls[layer.codeMotion.engine] || "" }, "*");
    });
    addEventListener("message", (event) => {
      if (event.source !== frame.contentWindow || event.origin !== "null" || event.data?.protocol !== "track-content-code-motion-v1" || event.data.token !== state.token) return;
      const message = event.data;
      if (message.type === "hello") return;
      if (message.type === "ready") {
        state.initialized = true;
        state.resolveReady?.();
        state.resolveReady = state.rejectReady = null;
        sendFrame(state);
        return;
      }
      if (message.type === "rendered" && message.requestId === state.requestId) {
        settleFrame(state);
        return;
      }
      if (message.type === "error") {
        failState(state, "Rendu CodeMotion impossible : " + String(message.message || "erreur sandboxée").slice(0, 500));
      }
    });
  }
  const wait = async () => {
    while (pending.size) await Promise.all([...pending.values()]);
  };
  const wrappedWait = async () => {
    if (typeof originalWait === "function") await originalWait();
    await wait();
  };
  if (states.size) {
    Object.defineProperty(window, "__hfWaitForSeekCompletion", {
      configurable: true,
      get: () => wrappedWait,
      set: (value) => { originalWait = value; },
    });
  }
  return { requestFrame, wait, states };
}

export function codeMotionBridgeScript(layers, runtimes) {
  if (!layers.some((layer) => layer.codeMotion)) return "";
  const sandboxHtml = buildCodeMotionSandboxHtml();
  const runtimeUrls = Object.create(null);
  for (const [engine, source] of Object.entries(runtimes)) {
    runtimeUrls[engine] = "data:text/javascript;base64," + Buffer.from(source, "utf8").toString("base64");
  }
  const serializedLayers = layers.map((layer) => layer.codeMotion ? {
    clipId: layer.clipId,
    codeMotion: normalizeCodeMotionSpec(layer.codeMotion),
    codeMotionParams: layer.codeMotionParams || {},
  } : null).filter(Boolean);
  return "const codeMotionBridge=(" + installCodeMotionBridge.toString() + ")(" + safeJson(serializedLayers) + "," + safeJson(runtimes) + "," + safeJson(runtimeUrls) + "," + safeJson(sandboxHtml) + ");";
}
