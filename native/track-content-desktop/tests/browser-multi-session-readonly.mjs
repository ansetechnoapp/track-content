// Read-only restart verification for the persistent CEF contexts.
import assert from 'node:assert/strict';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { findExecutable } from '../agent-control/core.mjs';
import { call, targets } from '../agent-control/cdp.mjs';

const output = path.resolve(process.argv[2] || '');
if (!path.isAbsolute(output)) throw new Error('Dossier de sortie absolu requis.');
await mkdir(output, { recursive: true });
const fixture = JSON.parse(await readFile(path.join(output, 'fixture.json'), 'utf8'));
const catalog = JSON.parse(await readFile(path.join(output, 'profile/LocalAppData/TrackContent/Desktop/cef-browser/browser-sessions.json'), 'utf8'));
const workId = fixture.session_id;
assert.ok(catalog.sessions.some((session) => session.id === 'default'));
assert.ok(catalog.sessions.some((session) => session.id === workId));
const executable = await findExecutable();
const discovered = await targets(executable, 'chrome_sites');
const candidates = discovered.targets.filter((target) => target.url === fixture.url);

async function read(targetId) {
  const response = await call(executable, {
    surface: 'chrome_sites',
    target_id: targetId,
    method: 'Runtime.evaluate',
    params: {
      expression: `(async()=>{
        const who=await fetch('/whoami',{credentials:'include'}).then(r=>r.json());
        const value=await new Promise((resolve,reject)=>{
          const req=indexedDB.open('multi-account-fixture-v2');
          req.onerror=()=>reject(req.error);
          req.onsuccess=()=>{const db=req.result,read=db.transaction('markers').objectStore('markers').get('account');read.onsuccess=()=>{db.close();resolve(read.result)};read.onerror=()=>{db.close();reject(read.error)}};
        });
        return {cookie:who.cookie,localStorage:localStorage.getItem('account-marker'),indexedDB:value,url:location.href};
      })()`,
      returnByValue: true,
      awaitPromise: true,
    },
  });
  return response.result.result.value;
}

const observed = [];
for (const target of candidates) {
  observed.push({ target_id: target.id, title: target.title, state: await read(target.id) });
}
const personnel = observed.find((entry) => entry.state.cookie === 'account=Personnel');
const travail = observed.find((entry) => entry.state.cookie === 'account=Travail');
assert.ok(personnel, 'Personnel HttpOnly cookie remains after relaunch');
assert.ok(travail, 'Travail HttpOnly cookie remains after relaunch');
assert.equal(personnel.state.localStorage, 'Personnel');
assert.equal(personnel.state.indexedDB, 'Personnel');
assert.equal(travail.state.localStorage, 'Travail');
assert.equal(travail.state.indexedDB, 'Travail');
const report = {
  schema_version: 1,
  read_only: true,
  fixture_url: fixture.url,
  session_ids: { default: 'default', travail: workId },
  targets_seen: observed,
  session_targets: { personnel: personnel.target_id, travail: travail.target_id },
  no_storage_writes: true,
  passed: true,
};
await writeFile(path.join(output, 'restart-readonly-probe.json'), JSON.stringify(report, null, 2));
process.stdout.write(`${JSON.stringify(report)}\n`);
