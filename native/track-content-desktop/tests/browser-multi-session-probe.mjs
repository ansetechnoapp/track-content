// Probe same-origin cookies and browser storage through the real CEF CDP targets.
import assert from 'node:assert/strict';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { findExecutable } from '../agent-control/core.mjs';
import { call, screenshot, targets } from '../agent-control/cdp.mjs';

const [outputArg, defaultId, workId] = process.argv.slice(2);
const output = path.resolve(outputArg || '');
if (!path.isAbsolute(output) || !defaultId || !workId || defaultId === workId) {
  throw new Error('Usage: node browser-multi-session-probe.mjs <output-dir> <default-target-id> <work-target-id>');
}
await mkdir(output, { recursive: true });
const executable = await findExecutable();
const surface = 'chrome_sites';
const fixtureMetadata = JSON.parse(await readFile(path.join(output, 'fixture.json'), 'utf8'));
const fixture = fixtureMetadata.url;

async function page(targetId) {
  const inventory = await targets(executable, surface);
  const target = inventory.targets.find((entry) => entry.id === targetId);
  assert.ok(target, `CDP target ${targetId} remains open`);
  assert.equal(target.url, fixture, `target ${targetId} is on the same fixture URL`);
  const evaluate = async (expression) => call(executable, {
    surface,
    target_id: targetId,
    method: 'Runtime.evaluate',
    params: { expression, returnByValue: true, awaitPromise: true },
  }).then((response) => response.result.result.value);
  return { target, evaluate };
}

async function setAccount(targetId, label) {
  const { evaluate } = await page(targetId);
  return evaluate(`(async()=>{
    await fetch('/set?tag=${label}',{credentials:'include'});
    localStorage.setItem('account-marker','${label}');
    await new Promise((resolve,reject)=>{
      const req=indexedDB.open('multi-account-fixture-v2',1);
      req.onupgradeneeded=()=>{if(!req.result.objectStoreNames.contains('markers'))req.result.createObjectStore('markers')};
      req.onerror=()=>reject(req.error);
      req.onsuccess=()=>{const db=req.result,tx=db.transaction('markers','readwrite');tx.objectStore('markers').put('${label}','account');tx.oncomplete=()=>{db.close();resolve()};tx.onerror=()=>{db.close();reject(tx.error)}};
    });
    return 'written';
  })()`);
}

process.stdout.write('probe_personnel_start\n');
await setAccount(defaultId, 'Personnel');
process.stdout.write('probe_personnel_done\nprobe_travail_start\n');
await setAccount(workId, 'Travail');
process.stdout.write('probe_travail_done\n');
async function readAccount(targetId) {
  const { evaluate } = await page(targetId);
  return evaluate(`(async()=>{
    const who=await fetch('/whoami',{credentials:'include'}).then(response=>response.json());
    const indexed=await new Promise((resolve,reject)=>{
      const req=indexedDB.open('multi-account-fixture-v2');
      req.onerror=()=>reject(req.error);
      req.onsuccess=()=>{const db=req.result,read=db.transaction('markers').objectStore('markers').get('account');read.onsuccess=()=>{db.close();resolve(read.result)};read.onerror=()=>{db.close();reject(read.error)}};
    });
    return {cookie:who.cookie,localStorage:localStorage.getItem('account-marker'),indexedDB:indexed,url:location.href};
  })()`);
}
const personnel = await readAccount(defaultId);
const work = await readAccount(workId);
assert.equal(personnel.cookie, 'account=Personnel', 'HttpOnly cookie is sent by Personnel');
assert.equal(work.cookie, 'account=Travail', 'HttpOnly cookie is sent by Travail');
assert.equal(personnel.localStorage, 'Personnel');
assert.equal(work.localStorage, 'Travail');
assert.equal(personnel.indexedDB, 'Personnel');
assert.equal(work.indexedDB, 'Travail');
const cookieMetadata = {};
for (const [name, targetId] of [['personnel', defaultId], ['travail', workId]]) {
  const response = await call(executable, {
    surface,
    target_id: targetId,
    method: 'Network.getAllCookies',
    params: {},
  });
  cookieMetadata[name] = response.result.cookies.find((cookie) => cookie.name === 'account');
  assert.equal(cookieMetadata[name]?.httpOnly, true, `${name} account cookie is HttpOnly in Chromium`);
}
assert.match(fixtureMetadata.session_id, /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/);
const first = await screenshot(executable, surface, path.join(output, 'cef-personnel-v4.png'), defaultId);
const second = await screenshot(executable, surface, path.join(output, 'cef-travail-v4.png'), workId);
const report = {
  schema_version: 1,
  launcher: path.resolve('native/track-content-desktop/tests/browser-multi-session-fixture.mjs'),
  probe: path.resolve('native/track-content-desktop/tests/browser-multi-session-probe.mjs'),
  fixture_url: fixture,
  session_ids: { default: 'default', travail: fixtureMetadata.session_id },
  targets: { personnel: defaultId, travail: workId },
  target_session_mapping_basis: 'Personnel target existed in the default session; the Travail selector was selected before creating the second page target and navigating it to the same fixture URL.',
  isolation: { personnel, travail: work },
  http_only_cookie_metadata: cookieMetadata,
  whoami_endpoint: 'returns request.headers.cookie from the local loopback HTTP server',
  screenshots: [first, second],
  passed: true,
};
await writeFile(path.join(output, 'isolation-probe.json'), JSON.stringify(report, null, 2));
process.stdout.write(`${JSON.stringify(report)}\n`);
