// Scénario e2e 1 : ouvrir chaque écran et chaque vue Studio sans aucune erreur.
//
// Lancer : pnpm run desktop:e2e   (binaire Desktop et ui-v2/dist déjà construits)
// Cible  : pont `--ui-bridge-only` + Edge headless. L'IPC natif WebView2 n'est pas couvert.
// Données: base, registre project/ et médias jetables; jamais la session ouverte.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SCREEN_IDS, STUDIO_VIEWS } from '../../../tools/ui-v2-capture/catalog.mjs';
import { PROJECT_ID, EXPECTED_ERRORS, sleep, startSession } from './helpers/ui-v2-fixture.mjs';

const SETTLE_MS = 900;

test('ouvrir chaque écran et chaque vue Studio sans erreur', { timeout: 300_000 }, async (t) => {
  const session = await startSession(t, { width: 1360, height: 860 });
  const { cdp, errors } = session;
  try {
    // Sans composition, les vues Studio ne montreraient que leur état vide.
    await session.rpc('studio.composition.create');
    await session.load();

    /** `expected` évite un faux vert : une navigation ignorée laisse l'écran précédent affiché. */
    const open = async (state, expected) => {
      await cdp.evaluate(`window.__TC_CAPTURE__.applyState(${JSON.stringify({ ...state, settleMs: SETTLE_MS, keepToasts: true })})`);
      const shown = await cdp.evaluate('window.__TC_CAPTURE__.inspect()');
      for (const [key, value] of Object.entries(expected)) assert.equal(shown[key], value, `navigation ignorée (${key})`);
      // Un délai fixe échoue sur une machine chargée : on attend la fin des squelettes.
      const stuck = await cdp.evaluate(`(async () => {
        const until = Date.now() + 10000;
        const list = (selector) => [...document.querySelectorAll(selector)].map((el) => el.textContent.trim() || el.getAttribute('aria-label'));
        while (Date.now() < until && list('.async-view-skeleton').length) await new Promise((r) => setTimeout(r, 100));
        return [...list('.async-view-state.error').map((t) => 'vue en erreur: ' + t), ...list('.async-view-skeleton').map((t) => 'jamais chargée: ' + t)];
      })()`);
      const found = errors.splice(0).filter((error) => !EXPECTED_ERRORS.some((pattern) => pattern.test(error)));
      const problems = [...stuck, ...new Set(found)];
      assert.equal(problems.length, 0, `\n${problems.join('\n')}`);
    };

    await t.test('démarrage', async () => {
      await open({}, {});
      // Preuve d'isolation : le pont montre le projet synthétique, pas un projet réel.
      assert.equal(await cdp.evaluate('window.__TC_CAPTURE__.inspect().activeProject.projectId'), PROJECT_ID);
    });

    // Témoin : sans lui, un collecteur débranché ferait passer tout le reste au vert.
    await t.test('le collecteur voit une erreur volontaire', async () => {
      await cdp.evaluate(`console.error('e2e-canary'); setTimeout(() => { throw new Error('e2e-canary'); }, 0); new Promise((r) => setTimeout(r, 300))`);
      await sleep(100);
      const seen = errors.splice(0).join('\n');
      assert.match(seen, /console\.error: e2e-canary/);
      assert.match(seen, /exception: Error: e2e-canary/);
    });

    for (const screen of SCREEN_IDS) {
      const expected = screen === 'import' ? 'projects' : screen;
      await t.test(`écran ${screen}`, async () => open({ screen }, { screen: expected }));
    }
    for (const { id: view } of STUDIO_VIEWS) {
      await t.test(`vue Studio ${view}`, async () => open({ studioView: view }, { screen: 'editing_studio', studioView: view }));
    }
  } finally {
    await session.close();
  }
});
