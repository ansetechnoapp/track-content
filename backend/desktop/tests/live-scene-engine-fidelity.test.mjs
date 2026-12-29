/**
 * Fidélité du moteur LiveScene (Lots LS4-A, LS4-A.1, LS4-B & CapCut Evolution) : 10 essais bloquants dans un vrai Edge/Chromium sans fenêtre.
 * Les scènes sont assemblées avec les vrais fichiers du moteur, comme `render_motion_craft_html` (motion_craft.rs).
 * Tout est écrit dans os.tmpdir() puis supprimé : ni le dépôt ni la base utilisateur ne sont touchés.
 */
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import test, { after, before } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
// Les drapeaux livrés, pas une copie : l’essai vérifie le module qu’utilisent les rendus.
import * as isolation from '../resources/motion-runtimes/tc-browser-session.mjs';

const DESKTOP_DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const RUNTIMES_DIR = path.join(DESKTOP_DIR, 'resources', 'motion-runtimes');
const RENDERER = path.join(RUNTIMES_DIR, 'studio-motion-craft-render.mjs');
const BUNDLED_FFMPEG = path.join(DESKTOP_DIR, 'runtime', 'ffmpeg.exe');
const FFMPEG = fs.existsSync(BUNDLED_FFMPEG) ? BUNDLED_FFMPEG : 'ffmpeg';
const BROWSER_CANDIDATES = [
  process.env.TC_MOTION_BROWSER,
  'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe',
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  'C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe',
];
const WIDTH = 1920;
const HEIGHT = 1080;
const TEST_TIMEOUT_MS = 120_000;

// Mêmes valeurs que DesignTokens::default() (niche_forge/store_skills.rs).
const TOKENS = {
  canvasBgHex: '#111318',
  surfaceBgHex: '#1A1D24',
  borderSubtleHex: '#2A2F3A',
  textPrimaryHex: '#F8FAFC',
  textMutedHex: '#94A3B8',
  accentPrimaryHex: '#3B82F6',
  accentSecondaryHex: '#22C55E',
  accentDangerHex: '#EF4444',
  bottomSafeZonePx: 110,
};

const readRuntime = (name) => fs.readFileSync(path.join(RUNTIMES_DIR, name), 'utf8');
const escapeScript = (source) => source.replaceAll('</', '<\\/');

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function buildSceneHtml({
  component,
  params = {},
  sceneOverrides = { elements: {}, added: [] },
  durationSec = 4,
  interactive = false,
}) {
  const config = {
    component,
    width: WIDTH,
    height: HEIGHT,
    durationSec,
    tokens: TOKENS,
    params,
    sceneOverrides,
    interactive,
    initialTimeSec: 0,
  };
  const gsap = component === 'custom_html' && params.useGsap !== false
    ? `<script>${escapeScript(readRuntime('gsap-3.14.2/gsap.min.js'))}</script>`
    : '';
  const three = component === 'custom_html' && params.useThree === true
    ? `<script id="mc-three-core-src" type="text/plain">${escapeScript(readRuntime('three-0.180.0/three.core.min.js'))}</script>
<script id="mc-three-src" type="text/plain">${escapeScript(readRuntime('three-0.180.0/three.module.min.js'))}</script>
<script type="module">
const coreSrc = document.getElementById('mc-three-core-src')?.textContent || '';
const moduleSrc = document.getElementById('mc-three-src')?.textContent || '';
const coreUrl = URL.createObjectURL(new Blob([coreSrc], { type: 'text/javascript' }));
let moduleUrl = null;
try {
  const patchedModuleSrc = moduleSrc.replaceAll('"./three.core.min.js"', JSON.stringify(coreUrl));
  moduleUrl = URL.createObjectURL(new Blob([patchedModuleSrc], { type: 'text/javascript' }));
  window.THREE = await import(moduleUrl);
} catch (err) {
  window.__tcErrors = window.__tcErrors || [];
  window.__tcErrors.push({ stage: 'three_import', message: String(err) });
} finally {
  if (moduleUrl) URL.revokeObjectURL(moduleUrl);
  URL.revokeObjectURL(coreUrl);
}
window.__tcThreeReady = true;
window.dispatchEvent(new Event('tc-three-ready'));
</script>`
    : '';
  const replacements = {
    __MC_WIDTH__: String(WIDTH),
    __MC_HEIGHT__: String(HEIGHT),
    __MC_CANVAS_BG__: TOKENS.canvasBgHex,
    __MC_BG_GLOW__: 'none',
    __MC_TEXT_PRIMARY__: TOKENS.textPrimaryHex,
    __MC_TEXT_MUTED__: TOKENS.textMutedHex,
    __MC_SURFACE_BG__: TOKENS.surfaceBgHex,
    __MC_BORDER_SUBTLE__: TOKENS.borderSubtleHex,
    __MC_ACCENT_PRIMARY__: TOKENS.accentPrimaryHex,
    __MC_ACCENT_SECONDARY__: TOKENS.accentSecondaryHex,
    __MC_ACCENT_DANGER__: TOKENS.accentDangerHex,
    __MC_BOTTOM_PAD__: String(TOKENS.bottomSafeZonePx + 48),
    __MC_SPEAKER_BOTTOM__: String(TOKENS.bottomSafeZonePx + 16),
    __MC_GSAP_SCRIPT__: gsap,
    '<!-- __MC_THREE_SCRIPT__ -->': three,
    __MC_CONFIG_JSON__: escapeScript(JSON.stringify(config)),
    __MC_LIVE_RUNTIME_JS__: escapeScript(readRuntime('live-scene-runtime.js')),
  };
  return Object.entries(replacements).reduce(
    (html, [token, value]) => html.replaceAll(token, () => value),
    readRuntime('motion-craft-stage.html')
  );
}

function killTree(pid) {
  if (process.platform === 'win32') {
    spawnSync('taskkill', ['/PID', String(pid), '/T', '/F'], { stdio: 'ignore', windowsHide: true });
  } else {
    try { process.kill(pid, 'SIGKILL'); } catch { /* déjà terminé */ }
  }
}

async function waitFor(label, probe, timeoutMs = 20_000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const value = await probe();
      if (value) return value;
    } catch { /* pas encore prêt */ }
    await sleep(60);
  }
  throw new Error(`Délai dépassé : ${label}.`);
}

async function launchBrowser(profileDir) {
  const exe = BROWSER_CANDIDATES.find((candidate) => candidate && fs.existsSync(candidate));
  assert.ok(exe, 'Edge ou Chrome est requis pour vérifier le moteur LiveScene.');
  fs.mkdirSync(profileDir, { recursive: true });
  isolation.seedIsolatedProfilePreferences(profileDir);
  const proc = spawn(
    exe,
    isolation.buildIsolatedBrowserArgs(0, profileDir, WIDTH, HEIGHT),
    { stdio: 'ignore', windowsHide: true }
  );
  try {
    const port = await waitFor('port CDP du navigateur', () =>
      Number(fs.readFileSync(path.join(profileDir, 'DevToolsActivePort'), 'utf8').split('\n')[0])
    );
    const target = await waitFor('page CDP du navigateur', async () => {
      const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      return targets.find((entry) => entry.type === 'page' && entry.webSocketDebuggerUrl);
    });
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      ws.addEventListener('open', resolve, { once: true });
      ws.addEventListener('error', reject, { once: true });
    });
    const pending = new Map();
    let seq = 0;
    ws.addEventListener('message', (event) => {
      const msg = JSON.parse(String(event.data));
      pending.get(msg.id)?.(msg);
      pending.delete(msg.id);
    });
    const send = (method, params = {}) => new Promise((resolve, reject) => {
      seq += 1;
      const id = seq;
      const timer = setTimeout(() => {
        pending.delete(id);
        reject(new Error(`CDP sans réponse : ${method}`));
      }, 20_000);
      pending.set(id, (msg) => {
        clearTimeout(timer);
        if (msg.error) reject(new Error(`CDP ${method} : ${msg.error.message}`));
        else resolve(msg.result);
      });
      ws.send(JSON.stringify({ id, method, params }));
    });
    const evaluate = async (expression) => {
      const res = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
      if (res.exceptionDetails) {
        throw new Error(res.exceptionDetails.exception?.description || res.exceptionDetails.text);
      }
      return res.result.value;
    };
    await send('Page.enable');
    await send('Runtime.enable');
    await send('Emulation.setDeviceMetricsOverride', {
      width: WIDTH,
      height: HEIGHT,
      deviceScaleFactor: 1,
      mobile: false,
    });
    const close = async () => {
      const exited = new Promise((resolve) => { proc.once('exit', resolve); });
      send('Browser.close').catch(() => {});
      if (proc.exitCode === null) await Promise.race([exited, sleep(2_000)]);
      ws.close();
      if (proc.exitCode === null) killTree(proc.pid);
    };
    return { send, evaluate, close };
  } catch (err) {
    killTree(proc.pid);
    throw err;
  }
}

let tempRoot = '';
let browser = null;

before(async () => {
  tempRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'tc-ls4a-'));
  browser = await launchBrowser(path.join(tempRoot, 'profile'));
}, { timeout: TEST_TIMEOUT_MS });

after(async () => {
  try {
    await browser?.close();
  } finally {
    if (tempRoot) fs.rmSync(tempRoot, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
}, { timeout: TEST_TIMEOUT_MS });

/** Charge une scène dans le navigateur et lit l'état réellement affiché d'un élément. */
async function openScene(name, definition) {
  const htmlPath = path.join(tempRoot, `${name}.html`);
  fs.writeFileSync(htmlPath, buildSceneHtml(definition));
  const url = pathToFileURL(htmlPath).href;
  await browser.send('Page.navigate', { url });
  await waitFor(`scène ${name}`, () => browser.evaluate(
    `location.href === ${JSON.stringify(url)} && document.readyState === 'complete' && window.__tcReady === true`
  ));
  const read = (selector) => `(() => {
    const el = document.querySelector(${JSON.stringify(selector)});
    const cs = getComputedStyle(el);
    const rect = el.getBoundingClientRect();
    return {
      opacity: Number(cs.opacity),
      visibility: cs.visibility,
      y: cs.transform === 'none' ? 0 : new DOMMatrix(cs.transform).m42,
      left: rect.left,
      top: rect.top,
    };
  })()`;
  return {
    stateAt: (timeSec, selector) => browser.evaluate(`window.__tcSeek(${timeSec}); ${read(selector)}`),
    setOverrides: (overrides) => browser.evaluate(`new Promise((resolve) => {
      window.addEventListener('message', function onLayers(evt) {
        if (evt.data?.type !== 'ls-layers') return;
        window.removeEventListener('message', onLayers);
        resolve(true);
      });
      window.postMessage(${JSON.stringify({ type: 'ls-set-overrides', overrides })}, '*');
    })`),
  };
}

/** Lance le vrai moteur de rendu, comme `execute_headless_render`, et rend son code et son rapport JSON. */
function runRenderer(name, html, jobOptions) {
  const jobDir = path.join(tempRoot, name);
  fs.mkdirSync(jobDir, { recursive: true });
  const htmlPath = path.join(jobDir, 'scene.html');
  const jobPath = path.join(jobDir, 'job.json');
  const outputMp4Path = path.join(jobDir, 'scene.mp4');
  fs.writeFileSync(htmlPath, html);
  fs.writeFileSync(jobPath, JSON.stringify({
    htmlPath,
    outputMp4Path,
    width: WIDTH,
    height: HEIGHT,
    fps: 5,
    durationSec: 0.2,
    bottomSafeZonePx: TOKENS.bottomSafeZonePx,
    ffmpegPath: FFMPEG,
    ...jobOptions,
  }));
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [RENDERER, '--job', jobPath], {
      stdio: ['ignore', 'pipe', 'pipe'],
      windowsHide: true,
    });
    let stdout = '';
    let stderr = '';
    const timer = setTimeout(() => {
      killTree(child.pid);
      reject(new Error(`Rendu ${name} sans réponse après 90 s.`));
    }, 90_000);
    child.stdout.on('data', (chunk) => { stdout += chunk; });
    child.stderr.on('data', (chunk) => { stderr += chunk; });
    child.on('error', reject);
    child.on('close', (exitCode) => {
      clearTimeout(timer);
      let report = null;
      try { report = JSON.parse(stdout.trim()); } catch { /* signalé par les assertions */ }
      const mp4Bytes = fs.existsSync(outputMp4Path) ? fs.statSync(outputMp4Path).size : 0;
      resolve({ exitCode, report, mp4Bytes, log: `${stdout}\n${stderr}`.trim() });
    });
  });
}

const HERO = '[data-tc-id="hero"]';
const fmt = (state) => `opacité ${state.opacity.toFixed(3)}, y ${state.y.toFixed(1)} px`;

test('custom_html_annotated_preserves_gsap_opacity_and_transform', { timeout: TEST_TIMEOUT_MS }, async (t) => {
  const scene = await openScene('annotated', {
    component: 'custom_html',
    params: {
      html: `<div data-tc-id="hero" data-tc-label="Hero" data-tc-kind="text" data-tc-start="0.2" data-tc-duration="3.0">Test GSAP</div>
        <div data-tc-id="late" data-tc-label="Tardif" data-tc-kind="text" data-tc-start="1.5" data-tc-duration="2.0">Bloc tardif</div>`,
      script: `gsap.from('[data-tc-id="hero"]', { y: 36, opacity: 0, duration: 0.6, delay: 0.2, ease: 'power2.out' });
        gsap.to('[data-tc-id="late"]', { opacity: 0.4, duration: 0.5, delay: 1.5, ease: 'none' });`,
    },
  });
  const outside = await scene.stateAt(0.1, HERO);
  const early = await scene.stateAt(0.25, HERO);
  const settled = await scene.stateAt(1.0, HERO);
  const rewound = await scene.stateAt(0.25, HERO);
  const lateHidden = await scene.stateAt(1.4, '[data-tc-id="late"]');
  const lateFading = await scene.stateAt(1.6, '[data-tc-id="late"]');
  t.diagnostic(`t=0,10 s (hors fenêtre) : ${fmt(outside)}, ${outside.visibility}`);
  t.diagnostic(`t=0,25 s : ${fmt(early)} | t=1,00 s : ${fmt(settled)} | retour à t=0,25 s : ${fmt(rewound)}`);

  assert.ok(outside.opacity === 0 || outside.visibility === 'hidden', 'le bloc doit être caché hors de sa fenêtre');
  assert.ok(early.opacity > 0.01 && early.opacity < 0.75, `opacité GSAP écrasée : ${early.opacity}`);
  assert.ok(early.y > 8, `déplacement GSAP effacé : ${early.y}`);
  // power2.out, 0,05 s après le départ : 1 - (1 - 0,05 / 0,6)^3. Un départ décalé par le chargement échoue ici.
  assert.ok(Math.abs(early.opacity - 0.2297) <= 0.01, `départ du tween décalé : ${early.opacity}`);
  assert.ok(settled.opacity >= 0.98, `le bloc doit finir visible : ${settled.opacity}`);
  assert.ok(Math.abs(settled.y) <= 1.5, `le bloc doit finir en place : ${settled.y}`);
  // L'audit parcourt la scène avant la première image : un retour en arrière doit rejouer l'animation.
  assert.ok(Math.abs(rewound.opacity - early.opacity) <= 0.02, `opacité non rejouée : ${rewound.opacity}`);
  assert.ok(Math.abs(rewound.y - early.y) <= 1, `déplacement non rejoué : ${rewound.y}`);

  // gsap.to() doit partir de l'opacité réelle du bloc (1), pas du masque de fenêtre (0).
  t.diagnostic(`gsap.to() 1 -> 0,4 dès 1,5 s : t=1,40 s ${lateHidden.visibility}, t=1,60 s opacité ${lateFading.opacity.toFixed(3)} (attendu 0,880)`);
  assert.equal(lateHidden.visibility, 'hidden');
  assert.ok(Math.abs(lateFading.opacity - 0.88) <= 0.01, `départ de gsap.to() faussé : ${lateFading.opacity}`);
});

test('custom_html_ui_example_preserves_both_fade_and_translate', { timeout: TEST_TIMEOUT_MS }, async (t) => {
  // Exemple custom_html proposé par l'inspecteur (ui-v2/src/lib/studio/motionCraftLive.svelte.ts).
  const scene = await openScene('ui-example', {
    component: 'custom_html',
    params: {
      html: '<div data-tc-id="hero" data-tc-label="Titre Libre" data-tc-kind="text" style="font-size:78px;font-weight:900;text-align:center;">Scène HTML / GSAP Libre</div>',
      css: '',
      script: 'if (gsap) gsap.from("[data-tc-id=hero]", { y: 36, opacity: 0, duration: 0.6, ease: "power3.out" });',
      useGsap: true,
    },
  });
  const early = await scene.stateAt(0.05, HERO);
  const settled = await scene.stateAt(0.9, HERO);
  t.diagnostic(`t=0,05 s : ${fmt(early)} | t=0,90 s : ${fmt(settled)}`);

  assert.ok(settled.opacity - early.opacity > 0.25, `fondu perdu : ${early.opacity} -> ${settled.opacity}`);
  assert.ok(early.y - settled.y > 8, `déplacement perdu : ${early.y} -> ${settled.y}`);
  assert.ok(settled.opacity >= 0.98 && Math.abs(settled.y) <= 1.5, 'le titre doit finir visible et en place');
});

const STATIC_TITLE = '[data-tc-id="title"]';
const staticTitleScenes = (override) => {
  const sceneOverrides = { elements: { title: override }, added: [] };
  return [
    ['custom_html', {
      component: 'custom_html',
      params: { html: '<div data-tc-id="title" data-tc-label="Titre" data-tc-kind="text">Titre statique</div>' },
      sceneOverrides,
    }],
    ['proportional_bar_duel', {
      component: 'proportional_bar_duel',
      params: {
        title: 'Titre statique',
        items: [
          { name: 'Zapier', value: 129, displayValue: '129 $' },
          { name: 'Make', value: 16, displayValue: '16 $' },
        ],
      },
      sceneOverrides,
    }],
  ];
};

test('static_title_opacity_override_never_decays_over_time', { timeout: TEST_TIMEOUT_MS }, async (t) => {
  for (const [label, definition] of staticTitleScenes({ opacity: 0.9 })) {
    await openScene(`static-opacity-${label}`, definition);
    const byFrame = await browser.evaluate(`(() => {
      const el = document.querySelector(${JSON.stringify(STATIC_TITLE)});
      const seen = [];
      for (let f = 0; f <= 60; f += 1) {
        window.__tcSeek(f / 30);
        seen.push(Number(getComputedStyle(el).opacity));
      }
      return seen;
    })()`);
    t.diagnostic(`${label} : image 5 = ${byFrame[5]}, 1 s = ${byFrame[30]}, 2 s = ${byFrame[60]}`);
    for (const frame of [5, 30, 60]) {
      assert.ok(byFrame[frame] >= 0.88 && byFrame[frame] <= 0.92, `${label}, image ${frame} : ${byFrame[frame]}`);
    }
  }
});

test('static_title_fade_enter_preset_becomes_visible', { timeout: TEST_TIMEOUT_MS }, async (t) => {
  for (const [label, definition] of staticTitleScenes({ enterPreset: 'fade' })) {
    const scene = await openScene(`static-fade-${label}`, definition);
    const start = await scene.stateAt(0, STATIC_TITLE);
    const middle = await scene.stateAt(0.15, STATIC_TITLE);
    const end = await scene.stateAt(0.6, STATIC_TITLE);
    t.diagnostic(`${label} : t=0 -> ${start.opacity}, t=0,15 s -> ${middle.opacity.toFixed(3)}, t=0,6 s -> ${end.opacity}`);
    assert.ok(start.opacity < 0.05, `${label} : le fondu doit partir de 0 (${start.opacity})`);
    assert.ok(middle.opacity > 0.2, `${label} : le fondu ne progresse pas (${middle.opacity})`);
    assert.ok(end.opacity >= 0.98, `${label} : le titre reste invisible (${end.opacity})`);
  }
});

test('css_centered_block_dx_override_shifts_exactly_without_jump', { timeout: TEST_TIMEOUT_MS }, async (t) => {
  const card = '[data-tc-id="card"]';
  const scene = await openScene('css-centered', {
    component: 'custom_html',
    params: {
      html: '<div class="card" data-tc-id="card" data-tc-label="Carte" data-tc-kind="card">Carte centrée</div>',
      css: '.card { position: absolute; left: 50%; top: 50%; width: 600px; height: 200px; transform: translate(-50%, -50%); }',
    },
  });
  const rect0 = await scene.stateAt(0, card);
  await scene.setOverrides({ elements: { card: { dx: 10 } }, added: [] });
  let rect1 = null;
  for (let frame = 1; frame <= 5; frame += 1) rect1 = await scene.stateAt(frame / 30, card);
  await scene.setOverrides({ elements: {}, added: [] });
  const rect2 = await scene.stateAt(0.2, card);
  const shiftX = rect1.left - rect0.left;
  const shiftY = rect1.top - rect0.top;
  t.diagnostic(`avant (${rect0.left}, ${rect0.top}) ; après dx=10 et 5 seeks (${rect1.left}, ${rect1.top}) ; retouche retirée (${rect2.left}, ${rect2.top})`);

  assert.ok(Math.abs(shiftX - 10) <= 1.5, `décalage horizontal attendu 10 px, obtenu ${shiftX}`);
  assert.ok(Math.abs(shiftY) <= 1.5, `saut vertical de ${shiftY} px`);
  assert.ok(Math.abs(rect2.left - rect0.left) <= 1.5 && Math.abs(rect2.top - rect0.top) <= 1.5, 'la position d\'origine doit revenir');
});

test('malformed_custom_html_script_fails_render_explicitly', { timeout: TEST_TIMEOUT_MS }, async (t) => {
  const html = buildSceneHtml({
    component: 'custom_html',
    params: {
      html: '<div data-tc-id="hero" data-tc-label="Hero" data-tc-kind="text">Script cassé</div>',
      script: 'gsap.from(".hero", {',
    },
  });
  const run = await runRenderer('malformed-script', html, {});
  t.diagnostic(`code ${run.exitCode}, étape ${run.report?.stage}, erreur « ${run.report?.errors?.[0]?.message} », MP4 ${run.mp4Bytes} o`);

  assert.notEqual(run.exitCode, 0, run.log);
  assert.equal(run.report?.ok, false, run.log);
  assert.equal(run.report.stage, 'custom_html_script_error');
  assert.ok(run.report.errors.length >= 1);
  assert.equal(run.mp4Bytes, 0, 'aucun MP4 ne doit être écrit');
});

test('dom_collision_blocks_agent_but_warns_after_human_override', { timeout: TEST_TIMEOUT_MS }, async (t) => {
  // Deuxième ligne remontée de 70 px : elle recouvre la première dès que les deux sont affichées.
  const collision = buildSceneHtml({
    component: 'clean_typo_punch',
    params: { lines: ['Première ligne', 'Deuxième ligne'] },
    sceneOverrides: { elements: { line_1: { dy: -70 } }, added: [] },
    durationSec: 2,
  });
  const brokenImage = buildSceneHtml({
    component: 'custom_html',
    params: { html: '<img data-tc-id="photo" data-tc-label="Photo" data-tc-kind="image" src="absente.png" width="400" height="300" />' },
    durationSec: 2,
  });
  const auditTimesSec = [1.2];
  const [agent, human, broken] = await Promise.all([
    runRenderer('collision-agent', collision, { auditTimesSec, allowHumanOverrideWarnings: false }),
    runRenderer('collision-human', collision, { auditTimesSec, allowHumanOverrideWarnings: true }),
    runRenderer('broken-image-human', brokenImage, { auditTimesSec, allowHumanOverrideWarnings: true }),
  ]);
  const codes = (issues) => (issues || []).map((issue) => issue.code);
  t.diagnostic(`agent : code ${agent.exitCode}, bloquants [${codes(agent.report?.audit?.issues)}], MP4 ${agent.mp4Bytes} o`);
  t.diagnostic(`humain : code ${human.exitCode}, avertissements [${codes(human.report?.audit?.warnings)}], MP4 ${human.mp4Bytes} o`);
  t.diagnostic(`image cassée après retouche : code ${broken.exitCode}, bloquants [${codes(broken.report?.audit?.issues)}]`);

  assert.equal(agent.exitCode, 2, agent.log);
  assert.equal(agent.report?.ok, false);
  assert.equal(agent.report.stage, 'dom_pre_render_audit');
  assert.ok(codes(agent.report.audit.issues).includes('BOX_COLLISION'));
  assert.equal(agent.mp4Bytes, 0);

  assert.equal(human.exitCode, 0, human.log);
  assert.equal(human.report?.ok, true);
  assert.ok(codes(human.report.audit.warnings).includes('BOX_COLLISION'));
  assert.deepEqual(human.report.audit.issues, []);
  assert.ok(human.mp4Bytes > 0, 'le MP4 doit être écrit');

  assert.equal(broken.exitCode, 2, broken.log);
  assert.deepEqual(codes(broken.report?.audit?.issues), ['BROKEN_IMAGE']);
});

const tempProfiles = () => fs.readdirSync(os.tmpdir()).filter((name) => name.startsWith('tc-mc-cdp-'));

/** Compte les données personnelles d'un profil fermé. Ne lit que des nombres, jamais leur contenu. */
function countPersonalData(profileDir) {
  const files = fs.readdirSync(profileDir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.join(entry.parentPath, entry.name));
  const rows = (fileName, table) => files
    .filter((file) => path.basename(file) === fileName)
    .reduce((total, file) => {
      const db = new DatabaseSync(file, { readOnly: true });
      try {
        const known = db.prepare("SELECT count(*) AS n FROM sqlite_master WHERE type = 'table' AND name = ?").get(table).n;
        return total + (known ? db.prepare(`SELECT count(*) AS n FROM ${table}`).get().n : 0);
      } finally {
        db.close();
      }
    }, 0);
  const json = (fileName) => files
    .filter((file) => path.basename(file) === fileName)
    .map((file) => fs.readFileSync(file, 'utf8'));
  return {
    comptes: json('Preferences').reduce((n, raw) => n + (JSON.parse(raw).account_info ?? []).length, 0),
    jetons: rows('Web Data', 'token_service'),
    saisies: rows('Web Data', 'autofill'),
    cookies: rows('Cookies', 'cookies'),
    adresses: rows('History', 'urls'),
    favoris: json('Bookmarks').reduce((n, raw) => n + (raw.match(/"type":\s*"url"/g) ?? []).length, 0),
  };
}

test('isolated_edge_profile_blocks_signin_cleans_temp_and_supports_source_in_sec', { timeout: TEST_TIMEOUT_MS }, async (t) => {
  // Bloc visible à gauche avant 1 s, à droite ensuite : les images du MP4 disent quelle seconde a été cuite.
  const html = buildSceneHtml({
    component: 'custom_html',
    params: {
      html: `<div data-tc-id="avant" data-tc-label="Avant" data-tc-kind="shape" data-tc-start="0" data-tc-duration="0.9" style="position:absolute;left:0;top:0;width:900px;height:800px;background:#fff"></div>
        <div data-tc-id="apres" data-tc-label="Après" data-tc-kind="shape" data-tc-start="0.95" data-tc-duration="1.0" style="position:absolute;left:1000px;top:0;width:900px;height:800px;background:#fff"></div>`,
    },
    durationSec: 2,
  });
  const profileDir = path.join(tempRoot, 'profil-inspecte');
  const before = new Set(tempProfiles());
  const isolated = await launchBrowser(profileDir);
  let run;
  try {
    // Edge met plusieurs secondes à se connecter : le rendu, puis 25 s au total, lui en laissent le temps.
    [run] = await Promise.all([
      runRenderer('source-in', html, { sourceInSec: 1.0, durationSec: 0.4, fps: 5 }),
      sleep(25_000),
    ]);
  } finally {
    await isolated.close();
  }
  await sleep(500);

  const orphans = tempProfiles().filter((name) => !before.has(name));
  t.diagnostic(`rendu : code ${run.exitCode}, sourceInSec ${run.report?.sourceInSec}, ${run.report?.framesRendered} images, MP4 ${run.mp4Bytes} o ; dossiers restants : ${orphans.length}`);
  assert.equal(run.exitCode, 0, run.log);
  assert.equal(run.report?.sourceInSec, 1);
  assert.equal(run.report.framesRendered, 2);
  assert.ok(run.mp4Bytes > 0, 'le MP4 doit être écrit');
  assert.deepEqual(orphans, [], 'aucun profil temporaire ne doit rester');

  const frame = spawnSync(FFMPEG, ['-v', 'error', '-i', path.join(tempRoot, 'source-in', 'scene.mp4'),
    '-frames:v', '1', '-vf', 'scale=2:1:flags=area,format=gray', '-f', 'rawvideo', '-'], { windowsHide: true });
  const [left, right] = frame.stdout;
  t.diagnostic(`première image : luminosité gauche ${left}, droite ${right}`);
  assert.ok(right > left + 80, `le MP4 doit commencer à 1 s : gauche ${left}, droite ${right}`);

  const data = countPersonalData(profileDir);
  t.diagnostic(`profil après 25 s : ${JSON.stringify(data)}`);
  assert.deepEqual(data, { comptes: 0, jetons: 0, saisies: 0, cookies: 0, adresses: 0, favoris: 0 });
  const prefs = JSON.parse(fs.readFileSync(path.join(profileDir, 'Default', 'Preferences'), 'utf8'));
  assert.equal(prefs.signin?.allowed, false);
  assert.equal(prefs.edge?.implicit_signin_enabled, false);
});

test('svg_element_supports_drag_transform_and_inline_text_edit', { timeout: TEST_TIMEOUT_MS }, async (t) => {
  const scene = await openScene('svg-interactive', {
    component: 'workflow_pipeline_flow',
    durationSec: 4,
    interactive: true,
    params: {
      title: 'Flux SVG',
      nodes: [
        { label: 'Étape A', sublabel: 'Entrée', stepTimeSec: 0.1 },
        { label: 'Étape B', sublabel: 'Sortie', stepTimeSec: 0.2 },
      ],
      counters: [{ name: 'Nœuds', unit: 'actifs', mode: 'active_count' }],
    },
  });

  // Vérifie que les nœuds SVG <g data-tc-id="wf_node_i"> sont exposés par live-scene-runtime.js
  // et supportent le déplacement souris (transform-box: fill-box) + l'édition inline du <text>.
  const initial = await browser.evaluate(`(async () => {
    window.__tcSeek(2.0);
    const msgs = [];
    window.addEventListener('message', (ev) => {
      if (ev.data?.source === 'tc-live-scene') msgs.push(ev.data);
    });
    window.__tcMsgs = msgs;

    const layers = await new Promise((resolve) => {
      window.addEventListener('message', function onLayers(ev) {
        if (ev.data?.type !== 'ls-layers') return;
        window.removeEventListener('message', onLayers);
        resolve(ev.data.layers);
      });
      window.postMessage({ type: 'ls-set-overrides', overrides: { elements: {}, added: [] } }, '*');
    });

    const node0 = document.querySelector('[data-tc-id="wf_node_0"]');
    const node1 = document.querySelector('[data-tc-id="wf_node_1"]');
    const r0 = node0.getBoundingClientRect();
    const r1 = node1.getBoundingClientRect();
    return {
      isSvg0: node0 instanceof SVGElement && !(node0 instanceof HTMLElement),
      hasLayer0: layers.some((l) => l.id === 'wf_node_0'),
      hasLayer1: layers.some((l) => l.id === 'wf_node_1'),
      r0: { left: r0.left, top: r0.top, width: r0.width, height: r0.height },
      r1: { left: r1.left, top: r1.top, width: r1.width, height: r1.height },
    };
  })()`);
  assert.equal(initial.isSvg0, true, 'wf_node_0 doit être un SVGElement (non HTMLElement)');
  assert.equal(initial.hasLayer0, true, 'wf_node_0 doit apparaître dans ls-layers');
  assert.equal(initial.hasLayer1, true, 'wf_node_1 doit apparaître dans ls-layers');

  // Déplacement souris réel (pointerdown -> pointermove -> pointerup) sur wf_node_1.
  const dragResult = await browser.evaluate(`(async () => {
    const node1 = document.querySelector('[data-tc-id="wf_node_1"]');
    const before = node1.getBoundingClientRect();
    const sx = before.left + before.width / 2;
    const sy = before.top + before.height / 2;
    node1.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: sx, clientY: sy, bubbles: true }));
    window.dispatchEvent(new PointerEvent('pointermove', { button: 0, clientX: sx + 48, clientY: sy - 22, bubbles: true }));
    window.dispatchEvent(new PointerEvent('pointerup', { button: 0, clientX: sx + 48, clientY: sy - 22, bubbles: true }));
    window.__tcSeek(2.0);
    await new Promise((resolve) => setTimeout(resolve, 20));
    const after = node1.getBoundingClientRect();
    const cs = getComputedStyle(node1);
    const selected = window.__tcMsgs.find((m) => m.type === 'ls-select' && m.elementId === 'wf_node_1');
    return {
      dx: after.left - before.left,
      dy: after.top - before.top,
      transformBox: cs.transformBox,
      selected: Boolean(selected),
    };
  })()`);
  t.diagnostic(`drag SVG wf_node_1 : dx=${dragResult.dx.toFixed(1)}, dy=${dragResult.dy.toFixed(1)}, transformBox=${dragResult.transformBox}`);
  assert.equal(dragResult.selected, true, 'le clic souris sur wf_node_1 doit émettre ls-select');
  assert.equal(dragResult.transformBox, 'fill-box', 'un SVGElement déplacé doit utiliser transform-box: fill-box');
  assert.ok(Math.abs(dragResult.dx - 48) <= 3, `dx SVG attendu ~48 px, obtenu ${dragResult.dx}`);
  assert.ok(Math.abs(dragResult.dy - (-22)) <= 3, `dy SVG attendu ~-22 px, obtenu ${dragResult.dy}`);

  // Édition inline du <text data-mc-text-path="nodes.0.label"> dans wf_node_0 via <input id="tc-svg-inline-input">.
  await scene.setOverrides({ elements: { wf_node_0: { dx: 15, dy: 10 } }, added: [] });
  const editResult = await browser.evaluate(`(async () => {
    window.__tcSeek(2.0);
    const node0 = document.querySelector('[data-tc-id="wf_node_0"]');
    const label0 = node0.querySelector('[data-mc-text-path="nodes.0.label"]');
    label0.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, cancelable: true }));
    const inp = document.getElementById('tc-svg-inline-input');
    if (!inp) return { inputOpened: false };
    const beforeVal = inp.value;
    inp.value = 'Étape A modifiée';
    inp.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
    await new Promise((resolve) => setTimeout(resolve, 20));
    const patch = window.__tcMsgs.find((m) => m.type === 'ls-text-patch' && m.textPath === 'nodes.0.label');
    return {
      inputOpened: true,
      beforeVal,
      textAfter: label0.textContent,
      patchValue: patch ? patch.value : null,
      patchElementId: patch ? patch.elementId : null,
    };
  })()`);
  t.diagnostic(`édition inline SVG : ${JSON.stringify(editResult)}`);
  assert.equal(editResult.inputOpened, true, 'le double-clic sur un <text> SVG doit ouvrir #tc-svg-inline-input');
  assert.equal(editResult.beforeVal, 'Étape A');
  assert.equal(editResult.textAfter, 'Étape A modifiée');
  assert.equal(editResult.patchElementId, 'wf_node_0');
  assert.equal(editResult.patchValue, 'Étape A modifiée');
});

test('custom_html_use_three_loads_offline_and_seeks_deterministically', { timeout: TEST_TIMEOUT_MS }, async (t) => {
  await openScene('custom-three-offline', {
    component: 'custom_html',
    durationSec: 4,
    interactive: true,
    params: {
      useThree: true,
      useGsap: false,
      html: `<canvas id="gl-canvas" width="640" height="360"></canvas>
        <div data-tc-id="overlay_title" data-tc-label="Titre 3D" data-tc-kind="text" style="position:absolute;left:120px;top:90px;padding:16px 28px;font-size:48px;font-weight:800;color:#F8FAFC;background:rgba(17,19,24,0.75);border-radius:12px;">Cube 3D</div>`,
      css: '#gl-canvas { position:absolute; inset:0; width:1920px; height:1080px; display:block; }',
      script: `
        const scene = new THREE.Scene();
        const mesh = new THREE.Mesh(
          new THREE.BoxGeometry(1, 1, 1),
          new THREE.MeshBasicMaterial({ color: 0x3b82f6 })
        );
        scene.add(mesh);
        window.__tcThreeSeekLog = [];
        window.__tcThreeInfo = {
          revision: THREE.REVISION,
          isScene: scene instanceof THREE.Scene,
          childCount: scene.children.length,
        };
        window.__tcOnSeek = (timeSec) => {
          mesh.rotation.y = timeSec * Math.PI;
          mesh.position.x = timeSec * 2;
          window.__tcThreeSeekLog.push(Number(timeSec.toFixed(3)));
          window.__tcThreeMeshState = { rotY: mesh.rotation.y, posX: mesh.position.x };
        };
      `,
    },
  });

  const probe = await browser.evaluate(`(async () => {
    const msgs = [];
    window.addEventListener('message', (ev) => {
      if (ev.data?.source === 'tc-live-scene') msgs.push(ev.data);
    });
    window.__tcSeek(0.5);
    const s05a = { ...window.__tcThreeMeshState };
    window.__tcSeek(1.25);
    const s125 = { ...window.__tcThreeMeshState };
    window.__tcSeek(0.5);
    const s05b = { ...window.__tcThreeMeshState };

    const overlay = document.querySelector('[data-tc-id="overlay_title"]');
    const rect = overlay.getBoundingClientRect();
    const cx = rect.left + rect.width / 2;
    const cy = rect.top + rect.height / 2;
    const hit = document.elementFromPoint(cx, cy);
    overlay.dispatchEvent(new PointerEvent('pointerdown', { button: 0, clientX: cx, clientY: cy, bubbles: true }));
    window.dispatchEvent(new PointerEvent('pointerup', { button: 0, clientX: cx, clientY: cy, bubbles: true }));
    await new Promise((resolve) => setTimeout(resolve, 20));
    const selected = msgs.find((m) => m.type === 'ls-select' && m.elementId === 'overlay_title');

    return {
      errors: window.__tcErrors || [],
      threeLoaded: Boolean(window.THREE),
      info: window.__tcThreeInfo,
      s05a,
      s125,
      s05b,
      seekLog: window.__tcThreeSeekLog,
      hitIsOverlay: hit === overlay || overlay.contains(hit),
      selectedOverlay: Boolean(selected),
    };
  })()`);
  t.diagnostic(`Three.js info=${JSON.stringify(probe.info)}, seekLog=${JSON.stringify(probe.seekLog)}, errors=${JSON.stringify(probe.errors)}`);
  assert.deepEqual(probe.errors, [], `aucune erreur attendue lors du chargement hors-ligne de Three.js : ${JSON.stringify(probe.errors)}`);
  assert.equal(probe.threeLoaded, true, 'window.THREE doit être chargé hors-ligne');
  assert.equal(probe.info?.revision, '180');
  assert.equal(probe.info?.isScene, true);
  assert.equal(probe.info?.childCount, 1);
  assert.ok(Math.abs(probe.s125.rotY - 1.25 * Math.PI) <= 1e-6);
  assert.ok(Math.abs(probe.s05a.rotY - probe.s05b.rotY) <= 1e-6 && Math.abs(probe.s05a.posX - probe.s05b.posX) <= 1e-6, 'window.__tcOnSeek doit être déterministe');
  assert.deepEqual(probe.seekLog.slice(-3), [0.5, 1.25, 0.5]);
  assert.equal(probe.hitIsOverlay, true, 'la surcouche HTML [data-tc-id] doit rester au-dessus du canvas WebGL');
  assert.equal(probe.selectedOverlay, true, 'la surcouche HTML [data-tc-id] doit émettre ls-select au clic');
});
