// Scénarios e2e 2 à 5 (gestes du Studio), retouche humaine et pilotage agent, et deux non-régressions
// que check et build ne voient pas.
// Lancer avec le scénario 1 : pnpm run desktop:e2e. Chaque scénario a son profil jetable et
// génère ses médias; ffmpeg doit être dans le PATH (scénario 2).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { STUDIO_VIEWS } from '../../../tools/ui-v2-capture/catalog.mjs';
import { PROJECT_ID, sleep, startSession } from './helpers/ui-v2-fixture.mjs';

async function withSession(t, run) {
  const session = await startSession(t);
  try {
    await run(session);
    session.assertNoErrors();
  } finally {
    await session.close();
  }
}

/** Crée une chronologie par la CLI agent, comme le ferait un agent. */
function createTimeline(session, name, extra = {}) {
  return session.cli(['editing-studio', 'timeline', 'create'], { project_id: PROJECT_ID, name, ...extra }).composition;
}

function renameTimeline(session, composition, name) {
  return session.cli(['editing-studio', 'timeline', 'rename'], {
    project_id: PROJECT_ID, composition_id: composition.composition_id, expected_revision: composition.revision, name,
  });
}

const TABS = `[...document.querySelectorAll('.tl-chrono-tab')].map((el) => ({
  id: el.dataset.chronoId, name: el.querySelector('.tl-chrono-name').textContent.trim(), active: el.classList.contains('active'),
}))`;

const box = (session, selector, label) => session.waitFor(`(() => {
  const r = document.querySelector(${JSON.stringify(selector)})?.getBoundingClientRect();
  return r && r.width > 0 ? { x: r.x, y: r.y, w: r.width, h: r.height, cx: r.x + r.width / 2, cy: r.y + r.height / 2 } : null;
})()`, label);

// --- Scénario 2 --------------------------------------------------------------------------------

/** Une couleur franche par seconde : l'image affichée dit quel instant de la source on voit. */
const COLORS = ['red', 'lime', 'blue', 'yellow'];

function makeColorVideo(file) {
  const inputs = COLORS.flatMap((color) => ['-f', 'lavfi', '-i', `color=${color}:s=640x360:r=30:d=1`]);
  execFileSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...inputs,
    '-filter_complex', `concat=n=${COLORS.length}:v=1:a=0`,
    // libopenh264 : présent dans les ffmpeg sans licence GPL; -g court pour des recherches rapides.
    '-c:v', 'libopenh264', '-b:v', '2M', '-g', '15', '-pix_fmt', 'yuv420p', file], { stdio: 'pipe' });
}

const SHOWN_FRAME = `(() => {
  const video = document.querySelector('.preview-canvas video');
  if (!video || video.readyState < 2 || video.seeking) return null;
  const canvas = Object.assign(document.createElement('canvas'), { width: 1, height: 1 });
  const ctx = canvas.getContext('2d');
  ctx.drawImage(video, 0, 0, 1, 1);
  const [r, g, b] = ctx.getImageData(0, 0, 1, 1).data;
  const color = r > 150 && g > 150 ? 'yellow' : r > 150 ? 'red' : g > 150 ? 'lime' : b > 150 ? 'blue' : 'autre';
  // Horodatage de la barre d'outils : minutes:secondes.images (30 images par seconde).
  const [minutes, seconds, frames] = document.querySelector('.tl-tc').textContent.trim().split(/[:.]/).map(Number);
  return { color, videoSec: video.currentTime, playheadSec: minutes * 60 + seconds + frames / 30, paused: video.paused };
})()`;

test('scénario 2 : la vidéo de la vue Frame suit la tête de lecture', { timeout: 180_000 }, async (t) => {
  await withSession(t, async (session) => {
    const video = path.join(session.profile.root, 'couleurs.mp4');
    makeColorVideo(video);
    createTimeline(session, 'Plan couleurs', { source_path: video });
    await session.load();
    await session.show({ studioView: 'frame_review' });

    const ruler = await box(session, '.tl-ruler', 'règle de temps absente');
    const shown = () => session.cdp.evaluate(SHOWN_FRAME);
    const clickRuler = async (offset) => {
      await session.click(ruler.x + offset, ruler.cy);
      await sleep(400);
      return session.waitFor(SHOWN_FRAME, 'aucune image vidéo lisible');
    };

    // L'échelle dépend du zoom : on la mesure au lieu de la supposer.
    const probe = await clickRuler(96);
    assert.ok(probe.playheadSec > 0.3, `un clic sur la règle n'a pas déplacé la tête (${probe.playheadSec} s)`);
    const pixelsPerSecond = 96 / probe.playheadSec;

    for (const target of [2.5, 1.5, 3.5, 0.5]) {
      await session.click(ruler.x + target * pixelsPerSecond, ruler.cy);
      const state = await session.waitFor(`(() => {
        const s = ${SHOWN_FRAME};
        return s && Math.abs(s.playheadSec - ${target}) < 0.1 && s.color === '${COLORS[Math.floor(target)]}' ? s : null;
      })()`, `à ${target} s la vue devrait montrer ${COLORS[Math.floor(target)]}; vu ${JSON.stringify(await shown())}`, 6000);
      assert.ok(Math.abs(state.videoSec - state.playheadSec) < 0.05,
        `vidéo à ${state.videoSec} s, tête à ${state.playheadSec} s`);
    }

    // Glisser sur la règle (scrub), puis vérifier l'image au point de relâchement.
    await session.mouse('mousePressed', ruler.x + 0.5 * pixelsPerSecond, ruler.cy);
    for (const at of [1.2, 1.9, 2.5]) await session.mouse('mouseMoved', ruler.x + at * pixelsPerSecond, ruler.cy);
    await session.mouse('mouseReleased', ruler.x + 2.5 * pixelsPerSecond, ruler.cy);
    await session.waitFor(`(() => { const s = ${SHOWN_FRAME}; return s && s.color === 'blue' && Math.abs(s.videoSec - 2.5) < 0.1; })()`,
      'après le glissement, la vidéo ne montre pas 2,5 s', 6000);
  });
});

// --- Scénario 3 --------------------------------------------------------------------------------

test('scénario 3 : un push CLI ne change de chronologie que si on suit l’agent', { timeout: 180_000 }, async (t) => {
  await withSession(t, async (session) => {
    createTimeline(session, 'Alpha');
    let beta = createTimeline(session, 'Bêta');
    session.announceBridge();
    await session.load();
    await session.show({ studioView: 'montage_video' });

    const tabs = () => session.cdp.evaluate(TABS);
    const assertShown = async (name, message) => {
      const list = await tabs();
      assert.equal(list.find((tab) => tab.active)?.name, name, `${message} — onglets : ${JSON.stringify(list)}`);
    };
    const selectAlpha = async () => {
      const id = (await tabs()).find((tab) => tab.name === 'Alpha').id;
      const tab = await box(session, `.tl-chrono-tab[data-chrono-id="${id}"]`, 'onglet Alpha absent');
      await session.click(tab.cx, tab.cy);
      await session.waitFor(`document.querySelector('.tl-chrono-tab.active')?.dataset.chronoId === '${id}'`, 'Alpha non sélectionné');
    };
    const following = () => session.cdp.evaluate(`document.querySelector('.stage-follow-btn').getAttribute('aria-pressed') === 'true'`);
    const toggleFollow = async () => {
      const button = await box(session, '.stage-follow-btn', 'bouton « Suivre l’agent » absent');
      await session.click(button.cx, button.cy);
    };
    /** Renomme Bêta par la CLI et attend que l'interface l'ait reçu : sinon « rien n'a bougé » ne prouve rien. */
    const pushOnBeta = async (name) => {
      beta = renameTimeline(session, beta, name).composition;
      await session.waitFor(`${TABS}.some((tab) => tab.name === ${JSON.stringify(name)})`, `le push CLI « ${name} » n'est pas arrivé`);
      await sleep(400);
    };

    await selectAlpha();
    assert.equal(await following(), true, 'le suivi devrait être actif par défaut');
    await pushOnBeta('Bêta suivie');
    await assertShown('Bêta suivie', 'suivi actif : l’écran devait montrer la chronologie poussée');

    await selectAlpha();
    await toggleFollow();
    assert.equal(await following(), false, 'le bouton devait couper le suivi');
    await pushOnBeta('Bêta ignorée');
    await assertShown('Alpha', 'suivi coupé : l’écran ne devait pas quitter Alpha');

    await toggleFollow();
    assert.equal(await following(), true, 'le bouton devait réactiver le suivi');
    await pushOnBeta('Bêta reprise');
    await assertShown('Bêta reprise', 'suivi réactivé : l’écran devait rebasculer');
  });
});

// --- Scénario 4 --------------------------------------------------------------------------------

test('scénario 4 : l’ordre des chronologies glissées survit au rechargement', { timeout: 180_000 }, async (t) => {
  await withSession(t, async (session) => {
    for (const name of ['Un', 'Deux', 'Trois']) createTimeline(session, name);
    await session.load();
    await session.show({ studioView: 'montage_video' });

    const names = async () => (await session.cdp.evaluate(TABS)).map((tab) => tab.name);
    await session.waitFor(`${TABS}.length === 3`, 'trois onglets attendus');
    const before = await names();
    const tabs = await session.cdp.evaluate(TABS);
    const from = await box(session, `.tl-chrono-tab[data-chrono-id="${tabs[2].id}"]`, 'dernier onglet absent');
    const to = await box(session, `.tl-chrono-tab[data-chrono-id="${tabs[0].id}"]`, 'premier onglet absent');

    await session.mouse('mousePressed', from.cx, from.cy);
    const end = to.x + 4;
    for (let step = 1; step <= 8; step += 1) {
      await session.mouse('mouseMoved', from.cx + ((end - from.cx) * step) / 8, from.cy);
      await sleep(30);
    }
    await session.mouse('mouseReleased', end, from.cy);

    const expected = [before[2], before[0], before[1]];
    await session.waitFor(`JSON.stringify(${TABS}.map((tab) => tab.name)) === ${JSON.stringify(JSON.stringify(expected))}`,
      `ordre attendu après glissement : ${expected}, avant : ${before}`);
    await sleep(500);

    await session.reload();
    await session.show({ studioView: 'montage_video' });
    await session.waitFor(`${TABS}.length === 3`, 'onglets absents après rechargement');
    assert.deepEqual(await names(), expected, 'ordre perdu au rechargement');
    const stored = session.cli(['editing-studio', 'timeline', 'list', PROJECT_ID]).compositions.map((c) => c.name);
    assert.deepEqual(stored, expected, 'l’ordre vu par la CLI diffère de celui de l’écran');
  });
});

// --- Scénario 5 --------------------------------------------------------------------------------

test('scénario 5 : l’aperçu d’un clip Motion Craft s’affiche sans erreur', { timeout: 300_000 }, async (t) => {
  await withSession(t, async (session) => {
    const composition = createTimeline(session, 'Motion');
    const rendered = await session.rpc('studio.motion.craft.render', {
      component: 'clean_typo_punch',
      compositionId: composition.composition_id,
      durationSec: 2,
      fps: 24,
      width: 640,
      height: 360,
      params: { lines: ['SCENE E2E'] },
      insertOnTimeline: true,
    });
    assert.ok(rendered.insertedClipId, 'clip Motion Craft non inséré');
    await session.load();
    await session.show({ studioView: 'montage_video' });

    await session.waitFor(`Boolean(document.querySelector('.mc-live-overlay.is-ready iframe'))`,
      'aperçu vivant Motion Craft jamais prêt', 30_000);
    await sleep(800);

    // La scène vit dans une iframe : on lit son texte, puis on prouve que ses erreurs sont vues.
    const { frameTree } = await session.cdp.send('Page.getFrameTree');
    const childIds = new Set((frameTree.childFrames ?? []).map((child) => child.frame.id));
    const scene = session.contexts.filter((c) => c.auxData?.isDefault && childIds.has(c.auxData.frameId)).at(-1);
    assert.ok(scene, 'contexte de l’iframe introuvable : ses erreurs ne seraient pas surveillées');
    const inScene = async (expression) => (await session.cdp.send('Runtime.evaluate', {
      expression, contextId: scene.id, returnByValue: true,
    })).result.value;
    assert.match(await inScene('document.body.innerText'), /SCENE\s+E2E/i, 'le texte du clip n’est pas affiché');

    session.assertNoErrors();
    await inScene(`console.error('e2e-canary-iframe')`);
    await sleep(300);
    assert.match(session.errors.splice(0).join('\n'), /e2e-canary-iframe/, 'les erreurs de l’iframe échappent au collecteur');
  });
});

// --- Non-régressions ---------------------------------------------------------------------------

test('au repos, aucune vue Studio ne rappelle le même service en boucle', async (t) => {
  await withSession(t, async (session) => {
    await session.rpc('studio.composition.create');
    let calls = new Map();
    session.cdp.on('Network.webSocketFrameSent', ({ response }) => {
      const { method } = JSON.parse(response.payloadData);
      if (method) calls.set(method, (calls.get(method) ?? 0) + 1);
    });
    await session.load();

    for (const { id: studioView } of STUDIO_VIEWS) {
      await session.show({ studioView });
      await sleep(1500);
      calls = new Map();
      await sleep(2000);
      const looping = [...calls].filter(([, count]) => count > 4).map(([method, count]) => `${method} × ${count}`);
      assert.deepEqual(looping, [], `vue ${studioView} : appels répétés en 2 s au repos`);
    }
  });
});

/** Retient la réponse de `studio.bootstrap` quand on le demande, pour la livrer après un push. */
const HOLD_BOOTSTRAP = `
  window.__holdBootstrap = false;
  window.__releaseBootstrap = null;
  window.WebSocket = class extends WebSocket {
    held = new Set();
    send(data) {
      const frame = JSON.parse(data);
      if (window.__holdBootstrap && frame.method === 'studio.bootstrap') {
        window.__holdBootstrap = false;
        this.held.add(frame.id);
      }
      super.send(data);
    }
    set onmessage(handler) {
      super.onmessage = (event) => {
        if (this.held.delete(JSON.parse(event.data).id)) window.__releaseBootstrap = () => handler(event);
        else handler(event);
      };
    }
  };
`;

test('une relecture arrivée en retard n’efface pas un push CLI', async (t) => {
  await withSession(t, async (session) => {
    createTimeline(session, 'Alpha');
    const beta = createTimeline(session, 'Bêta');
    session.announceBridge();
    await session.cdp.send('Page.addScriptToEvaluateOnNewDocument', { source: HOLD_BOOTSTRAP });
    await session.load();
    await session.show({ studioView: 'montage_video' });
    const names = async () => (await session.cdp.evaluate(TABS)).map((tab) => tab.name).sort();
    await session.waitFor(`${TABS}.length === 2`, 'onglets de chronologie absents');

    // Retour sur la fenêtre : la relecture part, sa réponse (antérieure au push) reste en attente.
    await session.cdp.evaluate(`window.__holdBootstrap = true; window.dispatchEvent(new Event('focus'))`);
    await session.waitFor('Boolean(window.__releaseBootstrap)', 'aucune relecture retenue au retour sur la fenêtre');
    renameTimeline(session, beta, 'Bêta renommée');
    await session.waitFor(`${TABS}.some((tab) => tab.name === 'Bêta renommée')`, 'push CLI non reçu');

    await session.cdp.evaluate('window.__releaseBootstrap()');
    await sleep(1500);
    assert.deepEqual(await names(), ['Alpha', 'Bêta renommée'], 'la réponse périmée a réaffiché l’ancien nom');
  });
});

// --- Retouche humaine et pilotage agent --------------------------------------------------------

/** Garde la connexion de la page pour y livrer un événement, comme le ferait le moteur. */
const EXPOSE_SOCKET = `
  window.WebSocket = class extends WebSocket {
    constructor(...args) { super(...args); window.__tcSocket = this; }
  };
`;

const exposeSocket = (session) => session.cdp.send('Page.addScriptToEvaluateOnNewDocument', { source: EXPOSE_SOCKET });

const deliver = (session, event, payload) => session.cdp.evaluate(
  `window.__tcSocket.onmessage(new MessageEvent('message', { data: ${JSON.stringify(JSON.stringify({ event, payload }))} }))`,
);

const agentControl = (session, command) => deliver(session, 'agent.studio.control', { command });

const inspect = (session) => session.cdp.evaluate('window.__TC_CAPTURE__.inspect()');

const waitState = (session, condition, label, timeoutMs) => session.waitFor(
  `(() => { const s = window.__TC_CAPTURE__.inspect(); return ${condition} ? s : null; })()`, label, timeoutMs,
);

function editTimeline(session, composition, operations) {
  return session.cli(['editing-studio', 'timeline', 'edit'], {
    project_id: PROJECT_ID,
    composition_id: composition.composition_id,
    expected_revision: composition.revision,
    operations,
  }).composition;
}

const readTimeline = (session, compositionId) => session.cli(
  ['editing-studio', 'timeline', 'show', PROJECT_ID, compositionId],
).composition;

const textClip = (clipId, trackId, startSec, durationSec, extra = {}) => ({
  action: 'add_text_clip',
  clip_id: clipId,
  track_id: trackId,
  start_us: Math.round(startSec * 1e6),
  duration_us: Math.round(durationSec * 1e6),
  text: `Texte ${clipId}`,
  ...extra,
});

/** Point d'une piste de montage à un instant donné, dans la fenêtre. */
async function trackPoint(session, trackId, sec) {
  const lane = await box(session, `.tl-lane[data-track-id="${trackId}"]`, `piste ${trackId} absente`);
  const { timelinePxPerSec } = await inspect(session);
  return { x: lane.x + sec * timelinePxPerSec, y: lane.cy };
}

async function press(session, key, code, windowsVirtualKeyCode) {
  const event = { key, code, windowsVirtualKeyCode, modifiers: 2 };
  await session.cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...event });
  await session.cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
}

async function drag(session, from, dx, dy) {
  await session.mouse('mouseMoved', from.x, from.y, { buttons: 0 });
  await session.mouse('mousePressed', from.x, from.y);
  for (let step = 1; step <= 6; step += 1) {
    await session.mouse('mouseMoved', from.x + (dx * step) / 6, from.y + (dy * step) / 6);
    await sleep(30);
  }
}

const renderScene = (session, composition) => session.rpc('studio.motion.craft.render', {
  component: 'clean_typo_punch',
  compositionId: composition.composition_id,
  durationSec: 4,
  fps: 24,
  width: 640,
  height: 360,
  params: { lines: ['SCENE E2E'] },
  insertOnTimeline: true,
});

const LIVE_FRAME = '.mc-live-overlay.is-ready iframe';

/** Boîte d'un élément de la scène vivante, ramenée aux coordonnées de la fenêtre. */
async function sceneElementBox(session, elementId) {
  const frame = await box(session, LIVE_FRAME, 'scène vivante absente');
  const { frameTree } = await session.cdp.send('Page.getFrameTree');
  const childIds = new Set((frameTree.childFrames ?? []).map((child) => child.frame.id));
  const expression = `(() => {
    const r = document.querySelector('[data-tc-id="${elementId}"]')?.getBoundingClientRect();
    return r ? { x: r.x, y: r.y, w: r.width, h: r.height, viewW: innerWidth } : null;
  })()`;
  for (const context of session.contexts.filter((c) => c.auxData?.isDefault && childIds.has(c.auxData.frameId)).reverse()) {
    // Un contexte détruit par un rechargement de l'iframe répond par une erreur : on passe au suivant.
    const reply = await session.cdp.send('Runtime.evaluate', { expression, contextId: context.id, returnByValue: true })
      .catch(() => null);
    const r = reply?.result?.value;
    if (!r) continue;
    const scale = frame.w / r.viewW;
    return { cx: frame.x + (r.x + r.w / 2) * scale, cy: frame.y + (r.y + r.h / 2) * scale };
  }
  return null;
}

async function waitSceneElement(session, elementId, accept, label) {
  let last = null;
  for (let attempt = 0; attempt < 60; attempt += 1) {
    last = await sceneElementBox(session, elementId);
    if (last && accept(last)) return last;
    await sleep(100);
  }
  assert.fail(`${label} — dernière position : ${JSON.stringify(last)}`);
}

test('e2e-ls-undo-unified : Ctrl+Z dans la scène puis Ctrl+Y dans la timeline', { timeout: 300_000 }, async (t) => {
  await withSession(t, async (session) => {
    const composition = createTimeline(session, 'Motion');
    await renderScene(session, composition);
    await session.load();
    await session.show({ studioView: 'montage_video' });
    const { trackId } = await session.waitFor(`(() => {
      const lane = document.querySelector('.tl-lane'); return lane ? { trackId: lane.dataset.trackId } : null;
    })()`, 'piste absente');

    const clipPoint = await trackPoint(session, trackId, 2);
    await session.click(clipPoint.x, clipPoint.y);
    await waitState(session, 's.selectedClipId', 'scène non sélectionnée');
    const ruler = await box(session, '.tl-ruler', 'règle absente');
    const rulerX = ruler.x + 2 * (await inspect(session)).timelinePxPerSec;
    await session.click(rulerX, ruler.cy);
    await session.waitFor(`Boolean(document.querySelector('.mc-live-overlay.is-ready.is-interactive iframe'))`,
      'scène vivante jamais interactive', 30_000);
    await sleep(600);

    const before = await waitSceneElement(session, 'line_0', () => true, 'élément line_0 absent');
    const near = (at) => Math.abs(at.cx - before.cx) < 4 && Math.abs(at.cy - before.cy) < 4;
    const moved = (at) => Math.abs(at.cx - before.cx) > 25;
    const { revision: initial } = await inspect(session);

    await drag(session, { x: before.cx, y: before.cy }, 60, 40);
    await session.mouse('mouseReleased', before.cx + 60, before.cy + 40);
    await waitSceneElement(session, 'line_0', moved, 'le glissement n’a pas déplacé l’élément');
    const edited = await waitState(session, `s.revision > ${initial}`, 'retouche jamais enregistrée');

    // Le clavier est encore dans l'iframe : aucun clic hors de la scène avant Ctrl+Z.
    assert.equal(await session.cdp.evaluate('document.activeElement?.tagName'), 'IFRAME', 'la scène devait garder le focus');
    await press(session, 'z', 'KeyZ', 90);
    await waitSceneElement(session, 'line_0', near, 'Ctrl+Z n’a pas ramené l’élément');
    const undone = await waitState(session, `s.revision > ${edited.revision}`, 'l’annulation n’a pas créé de révision');

    await session.click(rulerX, ruler.cy);
    await press(session, 'y', 'KeyY', 89);
    await waitSceneElement(session, 'line_0', moved, 'Ctrl+Y n’a pas rétabli la retouche');
    const redone = await waitState(session, `s.revision > ${undone.revision}`, 'le rétablissement n’a pas créé de révision');
    await sleep(1500);
    assert.equal(readTimeline(session, composition.composition_id).revision, (await inspect(session)).revision,
      `révision enregistrée et révision affichée divergent (après ${redone.revision})`);
  });
});

test('e2e-ls-zorder-native-above : un texte posé au-dessus d’une scène reste cliquable', { timeout: 300_000 }, async (t) => {
  await withSession(t, async (session) => {
    const composition = createTimeline(session, 'Superposition');
    const { insertedClipId } = await renderScene(session, composition);
    // En haut de la timeline, donc devant la scène.
    editTimeline(session, readTimeline(session, composition.composition_id), [
      { action: 'add_track', track_id: 'piste-texte', name: 'Texte' },
      { action: 'move_track', track_id: 'piste-texte', index: 0 },
      textClip('texte-devant', 'piste-texte', 0, 4),
    ]);
    const saved = readTimeline(session, composition.composition_id);
    const sceneTrack = [...saved.video_clips].find((clip) => clip.clip_id === insertedClipId).track_id;
    await session.load();
    await session.show({ studioView: 'montage_video' });

    const scene = await trackPoint(session, sceneTrack, 2);
    await session.click(scene.x, scene.y);
    await waitState(session, `s.selectedClipId === ${JSON.stringify(insertedClipId)}`, 'scène non sélectionnée');
    await session.waitFor(`Boolean(document.querySelector('.mc-live-overlay.is-ready.is-interactive iframe'))`,
      'scène vivante jamais interactive', 30_000);

    const text = await box(session, '.stage-hit-box[data-hit-clip-id="texte-devant"]', 'texte absent de l’aperçu');
    await session.click(text.cx, text.cy);
    await waitState(session, `s.selectedClipId === 'texte-devant'`, 'l’iframe a masqué le texte au clic', 5000);
  });
});

test('e2e-reveal-in-timeline-xy : une sélection hors champ ramène le clip à l’écran', { timeout: 180_000 }, async (t) => {
  await withSession(t, async (session) => {
    const composition = createTimeline(session, 'Dix pistes');
    // Hauteur minimale : la piste 9 doit commencer sous le bord de la timeline.
    await session.cdp.send('Page.addScriptToEvaluateOnNewDocument', { source: "localStorage.setItem('tc_ui_v2_timeline_height', '180')" });
    editTimeline(session, composition, [
      ...Array.from({ length: 9 }, (_, i) => ({ action: 'add_track', track_id: `piste-${i + 2}`, name: `Piste ${i + 2}` })),
      textClip('debut', 'piste-2', 0, 2),
      textClip('loin', 'piste-9', 45, 2),
    ]);
    await exposeSocket(session);
    await session.load();
    await session.show({ studioView: 'montage_video' });

    const VISIBLE = `(() => {
      const scroll = document.querySelector('.tl-tracks-scroll');
      const lane = document.querySelector('.tl-lane[data-track-id="piste-9"]');
      if (!scroll || !lane) return null;
      const s = scroll.getBoundingClientRect(); const l = lane.getBoundingClientRect();
      const x = l.x + 45 * window.__TC_CAPTURE__.inspect().timelinePxPerSec;
      return { top: scroll.scrollTop, left: scroll.scrollLeft, 
        inY: l.top >= s.top - 1 && l.bottom <= s.bottom + 1, inX: x >= s.left && x < s.right };
    })()`;
    const before = await session.waitFor(VISIBLE, 'timeline absente');
    assert.deepEqual(before, { top: 0, left: 0, inY: false, inX: false }, 'le clip devait partir hors champ');

    await agentControl(session, { action: 'studio_timeline', clip_id: 'loin' });
    const after = await session.waitFor(`(() => { const v = ${VISIBLE}; return v && v.inX && v.inY ? v : null; })()`,
      'le clip n’est pas revenu dans le champ', 5000);
    assert.ok(after.top > 0, 'la timeline devait défiler verticalement');
    assert.ok(after.left > 0, 'la timeline devait défiler horizontalement');
    assert.equal((await inspect(session)).selectedClipId, 'loin');
  });
});

test('e2e-agent-control-7-fixes : le pilotage agent produit l’effet demandé', { timeout: 180_000 }, async (t) => {
  await withSession(t, async (session) => {
    const composition = createTimeline(session, 'Vingt-quatre images');
    editTimeline(session, composition, [
      { action: 'set_frame_rate', fps_num: 24, fps_den: 1 },
      textClip('c1', composition.tracks[0].track_id, 0, 2),
      textClip('c2', composition.tracks[0].track_id, 3, 2),
    ]);
    await exposeSocket(session);
    await session.load();
    await session.show({ studioView: 'montage_video' });

    await agentControl(session, { action: 'studio_timeline', playhead_us: 0, selected_clip_ids: ['c1', 'c2'] });
    const picked = await waitState(session, 's.selectedClipIds.length === 2', 'les deux clips devaient être sélectionnés', 5000);
    assert.deepEqual([...picked.selectedClipIds].sort(), ['c1', 'c2']);

    await agentControl(session, { action: 'studio_timeline_action', live_action: { step_frames: { frames: 24 } } });
    await waitState(session, 'Math.abs(s.playheadSec - 1) < 0.001', '24 images à 24 i/s devaient faire une seconde', 5000);

    await agentControl(session, { action: 'studio_panels', composition_panel: 'effects' });
    await waitState(session, `s.leftTab === 'Effets'`, 'le panneau Effets devait s’ouvrir', 5000);

    await agentControl(session, { action: 'studio_skills_control', operation: { action: 'open_guide', skill_id: 'jump_cut_silence' } });
    await waitState(session, `s.leftTab === 'Skills'`, 'l’onglet Skills devait s’ouvrir', 8000);
    const title = await session.waitFor(`document.querySelector('.skill-modal-title')?.textContent.trim()`, 'guide du skill absent');
    await session.waitFor(`[...document.querySelectorAll('.studio-island-body')].some((el) => el.innerText.includes(${JSON.stringify(title)}))`,
      `l’onglet Skills ne liste pas « ${title} »`);
  });
});

test('e2e-revision-monotonic-and-pointercancel : un geste coupé ne bloque rien, un retard n’écrase rien', { timeout: 180_000 }, async (t) => {
  await withSession(t, async (session) => {
    const created = createTimeline(session, 'Révision N');
    const trackId = created.tracks[0].track_id;
    const stale = editTimeline(session, created, [textClip('glisse', trackId, 0, 3)]);
    session.announceBridge();
    await exposeSocket(session);
    await session.load();
    await session.show({ studioView: 'montage_video' });
    await waitState(session, `s.revision === ${stale.revision}`, 'révision de départ absente');

    const grab = await trackPoint(session, trackId, 1.5);
    await drag(session, grab, 90, 0);
    await session.cdp.evaluate(`document.querySelector('.timeline-canvas-surface')
      .dispatchEvent(new PointerEvent('pointercancel', { bubbles: true, pointerId: 1 }))`);

    // Le geste humain réserve la timeline quelques secondes : l'agent est refusé, puis réessaie.
    assert.throws(() => renameTimeline(session, stale, 'Révision N+1'), /Zone tenue par l'utilisateur/);
    await sleep(5500);
    const fresh = renameTimeline(session, stale, 'Révision N+1').composition;
    await waitState(session, `s.revision === ${fresh.revision}`, 'le geste interrompu bloque encore les mises à jour', 5000);
    await session.mouse('mouseReleased', grab.x + 90, grab.y);
    await sleep(500);
    assert.equal((await inspect(session)).revision, fresh.revision, 'un geste annulé ne doit rien écrire');

    await deliver(session, 'studio.composition.updated', { projectId: PROJECT_ID, composition: stale, source: 'ui' });
    await sleep(800);
    assert.equal((await inspect(session)).revision, fresh.revision, 'une révision périmée a écrasé la plus récente');
    assert.deepEqual((await session.cdp.evaluate(TABS)).map((tab) => tab.name), ['Révision N+1']);
  });
});

test('e2e-hover-zero-rpc : survoler les clips n’appelle jamais le moteur', { timeout: 180_000 }, async (t) => {
  await withSession(t, async (session) => {
    const composition = createTimeline(session, 'Survol');
    const tracks = ['s1', 's2', 's3'];
    editTimeline(session, composition, [
      ...tracks.map((id) => ({ action: 'add_track', track_id: id, name: id })),
      ...tracks.flatMap((id, row) => Array.from({ length: 5 }, (_, i) => textClip(`${id}-${i}`, id, i * 2, 2, {
        x_percent: 50, y_percent: 25 + row * 25,
      }))),
    ]);
    let calls = new Map();
    session.cdp.on('Network.webSocketFrameSent', ({ response }) => {
      const { method } = JSON.parse(response.payloadData);
      if (method) calls.set(method, (calls.get(method) ?? 0) + 1);
    });
    await session.load();
    await session.show({ studioView: 'montage_video' });
    // La première entrée donne le focus à la fenêtre, ce qui resynchronise le Studio : hors mesure.
    await session.mouse('mouseMoved', 5, 5, { button: 'none', buttons: 0 });
    // Ce chargement appelle beaucoup le moteur : on attend deux secondes de calme.
    let quiet = false;
    for (let attempt = 0; attempt < 20 && !quiet; attempt += 1) {
      calls = new Map();
      await sleep(2000);
      quiet = calls.size === 0;
    }
    assert.ok(quiet, `l’interface au repos appelle sans cesse le moteur : ${JSON.stringify([...calls])}`);

    const stops = [];
    for (const id of tracks) for (let i = 0; i < 5; i += 1) stops.push(await trackPoint(session, id, i * 2 + 1));
    calls = new Map();
    const hoverStartedAt = Date.now();
    for (const { x, y } of stops) {
      await session.mouse('mouseMoved', x, y, { button: 'none', buttons: 0 });
      await sleep(70);
    }
    const first = await trackPoint(session, 's1', 1);
    await session.mouse('mouseMoved', first.x, first.y, { button: 'none', buttons: 0 });
    await session.waitFor(`Boolean(document.querySelector('.is-hovered-from-timeline'))`,
      'le survol de la timeline devait se voir dans l’aperçu', 3000);

    const hits = await session.cdp.evaluate(`[...document.querySelectorAll('.stage-hit-box')].map((el) => {
      const r = el.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    })`);
    assert.ok(hits.length >= 3, `trois textes attendus dans l’aperçu, vus : ${hits.length}`);
    for (let pass = 0; pass < 4; pass += 1) {
      for (const { x, y } of hits) {
        await session.mouse('mouseMoved', x, y, { button: 'none', buttons: 0 });
        await sleep(70);
      }
    }
    await sleep(300);
    // La relecture des baux part d'une minuterie de 10 s (IDLE_POLL_MS), pas du survol :
    // seul ce rythme est toléré, un appel de plus reste une erreur.
    const timerTicks = Math.floor((Date.now() - hoverStartedAt) / 10_000) + 1;
    if ((calls.get('workspace.lease.list') ?? 0) <= timerTicks) calls.delete('workspace.lease.list');
    assert.deepEqual([...calls], [], 'le survol a déclenché des appels au moteur');
  });
});

test('e2e-timeline-nle-overview-empty-and-atomic-undo : minimap, pistes vides et suppression multi-clips en 1 Undo', { timeout: 180_000 }, async (t) => {
  await withSession(t, async (session) => {
    const composition = createTimeline(session, 'NLE Complexe');
    const t1 = composition.tracks[0].track_id;
    editTimeline(session, composition, [
      { action: 'add_track', track_id: 'vide-1', name: 'Vide 1' },
      { action: 'add_track', track_id: 'vide-2', name: 'Vide 2' },
      textClip('c1', t1, 0, 4),
      textClip('c2', t1, 6, 4),
      textClip('c3', t1, 56, 4),
    ]);
    await exposeSocket(session);
    await session.load();
    await session.show({ studioView: 'montage_video' });

    const overview = await box(session, '.tl-overview-bar', 'barre minimap .tl-overview-bar absente');
    const initialScroll = await session.cdp.evaluate(`document.querySelector('.tl-tracks-scroll')?.scrollLeft ?? 0`);
    await session.click(overview.x + overview.w * 0.85, overview.cy);
    await session.waitFor(`(document.querySelector('.tl-tracks-scroll')?.scrollLeft ?? 0) > ${initialScroll}`, 'clic sur la minimap n’a pas fait défiler la timeline', 5000);

    await agentControl(session, { action: 'studio_timeline', hide_empty_tracks: true });
    const chip = await box(session, '.tl-empty-tracks-chip', 'pastille des pistes vides masquées absente');
    const hiddenLaneCount = await session.cdp.evaluate(`document.querySelectorAll('.tl-lane').length`);
    assert.equal(hiddenLaneCount, 1, `1 piste occupée attendue, vues : ${hiddenLaneCount}`);
    await session.click(chip.cx, chip.cy);
    await session.waitFor(`document.querySelectorAll('.tl-lane').length === 3`, 'clic sur la pastille n’a pas réaffiché les pistes vides', 5000);

    await agentControl(session, { action: 'studio_timeline', selected_clip_ids: ['c1', 'c2'] });
    await waitState(session, 's.selectedClipIds.length === 2', 'les deux clips c1/c2 devaient être sélectionnés', 5000);
    await agentControl(session, { action: 'studio_timeline_action', live_action: { delete_selected: { ripple: false } } });
    const countTextClips = async () =>
      (await session.rpc('studio.bootstrap', { projectId: PROJECT_ID })).compositions.find(
        (c) => c.composition_id === composition.composition_id,
      ).text_clips.length;
    await sleep(500);
    assert.equal(await countTextClips(), 1, 'les deux clips c1/c2 n’ont pas été supprimés atomiquement');

    await agentControl(session, { action: 'studio_timeline_action', live_action: 'undo' });
    await sleep(500);
    assert.equal(await countTextClips(), 3, 'un seul Undo devait restaurer les 2 clips supprimés');
  });
});
