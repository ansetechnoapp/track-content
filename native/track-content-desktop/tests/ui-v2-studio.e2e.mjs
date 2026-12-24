// Scénarios e2e 2 à 5 (gestes du Studio) et deux non-régressions que check et build ne voient pas.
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
