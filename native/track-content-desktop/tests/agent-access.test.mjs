import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import test from 'node:test';
import { cefProtocolVersion } from '../agent-control/core.mjs';
import { checkCatalog } from '../agent-control/rpc-catalog.mjs';
import { sandboxPaths, sandboxRoot } from '../agent-control/sandbox.mjs';

test('le catalogue des actions internes suit le code', async () => {
  const { current, fresh } = await checkCatalog();
  assert.ok(fresh, 'Lancer « pnpm run desktop:rpc-catalog ».');
  const methods = new Map(JSON.parse(current).methods.map((entry) => [entry.method, entry]));
  assert.equal(methods.get('studio.design.approve_board').gate, 'user_decision');
  assert.equal(methods.get('artifacts.purge').gate, 'irreversible');
  assert.equal(methods.get('studio.composition.delete_clip').gate, null);
  assert.deepEqual(methods.get('browser.session.rename').params, ['name', 'sessionId']);
});

test('la version du protocole CEF vient du moteur', async () => {
  const source = await readFile(new URL('../browser-runtime/src/protocol.rs', import.meta.url), 'utf8');
  assert.ok(source.includes(`PROTOCOL_VERSION: u32 = ${await cefProtocolVersion()};`));
});

test('un essai reste dans son dossier jetable', () => {
  const { directory, env } = sandboxPaths('essai-1');
  assert.equal(path.dirname(directory), sandboxRoot());
  assert.ok(env.TRACK_CONTENT_DESKTOP_DATA_DIR.endsWith(path.join('TrackContent', 'Desktop')));
  for (const name of ['..', '../x', 'A', '', 'a/b']) assert.throws(() => sandboxPaths(name));
});
