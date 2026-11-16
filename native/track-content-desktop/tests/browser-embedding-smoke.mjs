// Real Windows GUI + embedded CEF. No external browser, user profile or Google login.
// Usage: node tests/browser-embedding-smoke.mjs <absolute-exe> <new-absolute-output> [absolute-start-menu-shortcut] [--media-picker-only|--primary-selector-only|--restored-startup-only|--parent-loss-only]
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { createReadStream } from 'node:fs';
import { mkdir, readFile, readdir, rename, stat, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { DatabaseSync } from 'node:sqlite';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';
import { findExecutable, native, selectSession, submit } from '../agent-control/core.mjs';
import { call, connectPage, screenshot, targets } from '../agent-control/cdp.mjs';
import { withResourceLease, resourceLeaseEnvironment, registerResourceProcess } from '../../../tools/resource-scheduler.mjs';
import { prepareMedia, serveMedia, qualifyMedia } from './helpers/browser-media-fixture.mjs';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const helper = fileURLToPath(new URL('./helpers/browser-window-probe.ps1', import.meta.url));
const [executableArgument, output, thirdArgument, fourthArgument] = process.argv.slice(2);
const extraArguments = [thirdArgument, fourthArgument].filter(Boolean);
const shortcutArgument = extraArguments.find((argument) => !['--primary-selector-only', '--browser-ui-only', '--restored-startup-only', '--parent-loss-only', '--media-picker-only'].includes(argument));
const primarySelectorOnly = extraArguments.includes('--primary-selector-only') || extraArguments.includes('--browser-ui-only');
const restoredStartupOnly = extraArguments.includes('--restored-startup-only');
const parentLossOnly = extraArguments.includes('--parent-loss-only');
const mediaPickerOnly = extraArguments.includes('--media-picker-only');
const holdInitialFixtureLoad = !primarySelectorOnly && !mediaPickerOnly && !parentLossOnly && !restoredStartupOnly;
const coldStartScreen = primarySelectorOnly || mediaPickerOnly ? 'home' : 'montage-video';
const coldStartPanel = coldStartScreen === 'home' ? 'agents' : 'browser';
if (process.platform !== 'win32') throw new Error('This regression requires Windows and the real embedded CEF runtime.');
if (!path.isAbsolute(executableArgument || '') || !path.isAbsolute(output || '')) throw new Error('Provide absolute executable and new output directory paths.');
if (shortcutArgument && !path.isAbsolute(shortcutArgument)) throw new Error('The optional start-menu shortcut path must be absolute.');
const executable = path.resolve(await findExecutable(executableArgument));
const shortcut = shortcutArgument ? path.resolve(shortcutArgument) : undefined;
await mkdir(output); // Never overwrite an earlier run's evidence.
const mediaSamples = primarySelectorOnly || parentLossOnly ? [] : await prepareMedia(output);
const profile = path.join(root, 'work/browser-embedding-fixtures', randomUUID());
const data = path.join(profile, 'LocalAppData/TrackContent/Desktop');
const probeDirectory = path.join(output, 'win32');
await mkdir(path.join(data, 'cef-browser'), { recursive: true });
await mkdir(probeDirectory);
const workSession = randomUUID();
const pickerMediaPayload = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10, 1, 2, 3, 4]);
const downloadMediaPayload = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAFUlEQVR4nGMU2ZLyn4GBgYEJRIAwACCYAi8MUqkVAAAAAElFTkSuQmCC', 'base64');
let downloadProjectId;
let manualDownloadPageServed = false;
// Regression: Chrome remembers a non-default profile after session use. The
// global RequestContext must still open Personnel, without borrowing its data.
const cefProfile = path.join(data, 'cef-browser/profile');
await mkdir(path.join(cefProfile, workSession), { recursive: true });
await writeFile(path.join(cefProfile, 'Local State'), JSON.stringify({
  profile: { last_used: workSession, last_active_profiles: [], info_cache: {
    Default: { name: 'Personnel', is_using_default_name: false },
    [workSession]: { name: 'Travail', is_using_default_name: false },
  } },
}), { flag: 'wx' });
await writeFile(path.join(data, 'cef-browser/browser-sessions.json'), JSON.stringify({
  schema_version: 1,
  sessions: [{ id: 'default', name: 'Personnel' }, { id: workSession, name: 'Travail' }],
}), { flag: 'wx' });

const report = {
  schema_version: 1, started_at: new Date().toISOString(), executable, profile,
  launch_mode: shortcut ? 'start-menu-shortcut' : 'executable', ...(shortcut ? { shortcut } : {}),
  checks: [], phases: [], receipts: [], screenshots: [], builds: [], processes: [],
  scope: 'Real eframe app and hosted CEF on loopback, synthetic isolated browser-only profile. Tools autostart is disabled by a diagnostic-only flag; authenticated Tools persistence/save is a separate qualification and no acknowledgement is fabricated. WinEvent notices are queued in the callback, then HWND state is inspected by the pump; event_received_at and observed_at distinguish those times. Also 200 ms HWND polling; taskbar eligibility is derived from Win32 style and owner. This does not authenticate Google, inspect its policies, or qualify media downloads.',
};
const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
let fixturePageClicks = 0;
let fixtureClickObserverReady = false;
let initialFixtureLoadStarted = false;
let releaseInitialFixtureLoad = () => {};
const initialFixtureLoadGate = holdInitialFixtureLoad
  ? new Promise((resolve) => { releaseInitialFixtureLoad = resolve; })
  : Promise.resolve();
const check = (name, passed, detail) => {
  report.checks.push({ name, passed: Boolean(passed), observed_at: new Date().toISOString(), ...(detail === undefined ? {} : { detail }) });
  assert.ok(passed, name);
};
const cliContract = spawnSync(executable, ['--compact', '__track_content_invalid_command__'], {
  cwd: root, env: process.env, encoding: 'utf8', windowsHide: true, timeout: 20_000,
});
let cliError;
try { cliError = JSON.parse(cliContract.stderr.trim()); } catch {}
check('GUI-subsystem executable keeps compact CLI error JSON and exit code 2',
  cliContract.status === 2 && !cliContract.stdout.trim()
    && cliError?.schema_version === 1 && cliError?.ok === false,
  { status: cliContract.status, stdout: cliContract.stdout, stderr: cliContract.stderr, error: cliContract.error?.message });
let failure, probe, probeClosed, releaseProbe, application, applicationClosed, applicationExited, releaseApplication, releaseLauncher, applicationPid, sessionId, server;
let probeError = '', applicationError = '';
const deadline = Date.now() + 570_000;

async function until(description, callback, timeoutMs = 15_000, allowClosedApplication = false) {
  const end = Math.min(deadline, Date.now() + timeoutMs);
  let lastError;
  while (Date.now() < end) {
    try { const value = await callback(); if (value) return value; }
    catch (error) { lastError = error; }
    if (!allowClosedApplication && application && application.exitCode !== null) throw new Error(`Fixture GUI exited before ${description}: ${application.exitCode}. ${applicationError}`);
    if (probe && probe.exitCode !== null) throw new Error(`Win32 probe exited before ${description}: ${probe.exitCode}. ${probeError}`);
    await delay(125);
  }
  throw new Error(`Timed out waiting for ${description}${lastError ? `: ${lastError.message}` : ''}.`);
}

async function probeCommand(action, extra = {}) {
  const id = randomUUID();
  const temporary = path.join(probeDirectory, `${id}.tmp`);
  await writeFile(temporary, JSON.stringify({ id, action, ...extra }), { flag: 'wx' });
  await rename(temporary, path.join(probeDirectory, `${id}.request.json`));
  const result = await until(`Win32 ${action}`, async () => {
    try { return JSON.parse(await readFile(path.join(probeDirectory, `${id}.result.json`), 'utf8')); }
    catch (error) { if (error.code === 'ENOENT' || error instanceof SyntaxError) return undefined; throw error; }
  }, 12_000, true); // WM_CLOSE must not prevent the probe from collecting/cleaning after GUI exit.
  if (!result.ok) throw new Error(`Win32 ${action}: ${result.error}`);
  return result;
}

async function run(command) {
  const receipt = await submit(executable, { command }, { sessionId, agentId: 'browser-embedding-smoke' });
  report.receipts.push(receipt);
  return receipt.result.value;
}

async function state() { return (await selectSession(executable, sessionId)).state; }
async function cdpStatus() { return (await native(executable, ['browser', 'cdp'])).surfaces.find((entry) => entry.id === 'chrome_sites'); }
async function inventory() { return targets(executable, 'chrome_sites'); }
function cefProcessesForRoot(snapshot, rootPid) {
  const processesByPid = new Map(snapshot.processes.map((entry) => [entry.pid, entry]));
  const descendsFromRoot = (entry) => {
    const visited = new Set();
    let current = entry;
    while (current && !visited.has(current.pid)) {
      if (current.pid === rootPid) return true;
      visited.add(current.pid);
      current = processesByPid.get(current.parent_pid);
    }
    return false;
  };
  return snapshot.processes.filter((entry) =>
    path.basename(entry.executable).toLowerCase() === 'track-content-browser.exe'
      && descendsFromRoot(entry));
}
async function savedTabsSnapshot() {
  try { return JSON.parse(await readFile(path.join(data, 'cef-browser/browser-tabs.json'), 'utf8')); }
  catch (error) { return { error: error.message }; }
}
async function evaluate(targetId, expression, userGesture = false) {
  const response = await call(executable, { surface: 'chrome_sites', target_id: targetId,
    method: 'Runtime.evaluate', params: { expression, returnByValue: true, awaitPromise: true, ...(userGesture ? { userGesture: true } : {}) } });
  return response.result.result.value;
}

async function qualifyMediaPicker(targetId, fixtureOrigin) {
  const pickerSource = await readFile(path.join(root, 'native/track-content-desktop/src/sites/flow_browser/picker.js'), 'utf8');
  // Selection is bound to the exact page target and survives destination changes.
  const token = targetId;
  const page = await connectPage(executable, 'chrome_sites', targetId);
  const expression = (command, argument) =>
    `${pickerSource}(${JSON.stringify(command)},${JSON.stringify(token)},${argument === undefined ? 'undefined' : JSON.stringify(argument)})`;
  const runPicker = async (command, argument) => {
    const response = await page.send('Runtime.evaluate', {
      expression: expression(command, argument), returnByValue: true, awaitPromise: true,
    });
    if (response.exceptionDetails) throw new Error(`Picker ${command} raised in embedded CEF.`);
    return response.result.value;
  };
  const payload = pickerMediaPayload;
  let objectId;
  try {
    await runPicker('start');
    const setup = await page.send('Runtime.evaluate', { expression: `(()=>{
      const host=document.createElement('div');host.id='tc-media-picker-fixture';
      host.style.cssText='position:fixed;left:20px;top:20px;z-index:2147483000;background:#fff';
      const blobUrl=URL.createObjectURL(new Blob([new Uint8Array(${JSON.stringify([...payload])})],{type:'image/png'}));
      window.__tcMediaPickerBlobUrl=blobUrl;
      const blobImage=document.createElement('img');blobImage.id='tc-picker-blob';blobImage.alt='fixture blob';blobImage.src=blobUrl;
      const dataImage=document.createElement('img');dataImage.id='tc-picker-data';dataImage.alt='fixture data';dataImage.src='data:image/png;base64,${payload.toString('base64')}';
      const video=document.createElement('video');video.id='tc-picker-video';video.src=${JSON.stringify(`${fixtureOrigin}/picker-video.mp4`)};
      for(const media of [blobImage,dataImage,video])media.style.cssText='display:block;width:160px;height:90px';
      host.append(blobImage,dataImage,video);document.body.append(host);return true;
    })()`, returnByValue: true, awaitPromise: true });
    if (setup.exceptionDetails || setup.result.value !== true) throw new Error('Embedded CEF could not prepare picker fixture media.');
    const clicks = await page.send('Runtime.evaluate', {
      expression: `document.querySelector('#tc-picker-blob').click();document.querySelector('#tc-picker-data').click();document.querySelector('#tc-picker-video').click();true`,
      returnByValue: true, awaitPromise: true, userGesture: true,
    });
    if (clicks.exceptionDetails || clicks.result.value !== true) throw new Error('Embedded CEF did not deliver the synthetic media clicks.');
    const status = await runPicker('status');
    check('embedded CEF selects mixed temporary images and video with bounded status data',
      status.items.length === 3
        && status.items.map((item) => item.kind).join(',') === 'image,image,video'
        && status.items.map((item) => item.source_scheme).join(',') === 'blob,data,http'
        && status.items[0].url === '' && status.items[1].url === '', status.items);

    const opened = await page.send('Runtime.evaluate', {
      expression: expression('open-transfer', 1), returnByValue: false, awaitPromise: true, userGesture: true,
    });
    if (opened.exceptionDetails) throw new Error('Embedded CEF rejected the selected blob transfer.');
    objectId = opened.result.objectId;
    if (!objectId) throw new Error('Embedded CEF returned no remote stream object.');
    const next = await page.send('Runtime.callFunctionOn', {
      objectId,
        functionDeclaration: 'function(maximum){return this.read(maximum)}',
        arguments: [{ value: 4096 }], awaitPromise: true, returnByValue: true,
    });
    if (next.exceptionDetails) throw new Error('Embedded CEF could not read the selected blob stream.');
    const chunk = next.result.value;
    check('embedded CEF transfers exact blob bytes and signals EOF',
      chunk.eof === true && chunk.bytes === payload.length
        && Buffer.from(chunk.base64, 'base64').equals(payload), chunk);

    const close = await page.send('Runtime.callFunctionOn', {
      objectId,
      functionDeclaration: 'function(){return this.close()}', awaitPromise: true, returnByValue: true,
    });
    if (close.exceptionDetails) throw new Error('Embedded CEF could not cancel the selected stream.');
    await page.send('Runtime.releaseObject', { objectId });
    objectId = undefined;

    const beforeKeep = await runPicker('status');
    const retained = await runPicker('keep', [1]);
    check('embedded CEF retains failed media by selection index after a partial import',
      retained.active === false && retained.items.length === 1
        && retained.items[0].selection_index === 1 && retained.items[0].source_scheme === 'blob'
        && retained.items[0].url === '', { beforeKeep, retained });

    const tree = await page.send('Page.getFrameTree', {});
    const loaded = await page.send('Network.loadNetworkResource', {
      frameId: tree.frameTree.frame.id,
      url: `${fixtureOrigin}/picker-media.png`,
      options: { disableCache: false, includeCredentials: true },
    });
    const resource = loaded.resource;
    check('embedded CEF opens displayed HTTP media through Network.loadNetworkResource',
      resource.success === true && resource.httpStatusCode === 200 && typeof resource.stream === 'string', resource);
    const networkChunks = [];
    let networkEof = false;
    try {
      while (!networkEof) {
        const part = await page.send('IO.read', { handle: resource.stream, size: 262144 });
        networkChunks.push(Buffer.from(part.data, part.base64Encoded ? 'base64' : 'utf8'));
        networkEof = part.eof === true;
      }
      check('embedded CEF returns exact HTTP media bytes through IO.read',
        Buffer.concat(networkChunks).equals(payload), { bytes: Buffer.concat(networkChunks).length });
    } finally {
      await page.send('IO.close', { handle: resource.stream }).catch(() => undefined);
    }
  } finally {
    if (objectId) {
      await page.send('Runtime.callFunctionOn', {
        objectId, functionDeclaration: 'function(){return this.close()}', awaitPromise: true, returnByValue: true,
      }).catch(() => undefined);
      await page.send('Runtime.releaseObject', { objectId }).catch(() => undefined);
    }
    await page.send('Runtime.evaluate', { expression: `(()=>{
      ${pickerSource}('stop',${JSON.stringify(token)});
      const host=document.querySelector('#tc-media-picker-fixture');if(host)host.remove();
      if(window.__tcMediaPickerBlobUrl){URL.revokeObjectURL(window.__tcMediaPickerBlobUrl);delete window.__tcMediaPickerBlobUrl}
      return true;
    })()`, returnByValue: true, awaitPromise: true }).catch(() => undefined);
    page.close();
  }
}

async function recordPhase(name, capture = false, inspectBrowser = true) {
  await delay(225);
  const snapshot = await probeCommand('snapshot');
  const current = await state();
  const browser = inspectBrowser ? await cdpStatus() : undefined;
  const appRoots = snapshot.windows.filter((window) => window.pid === applicationPid && !window.child);
  const hosted = snapshot.windows.filter((window) => window.class_name === 'Chrome_WidgetWin_1');
  report.phases.push({ name, observed_at: new Date().toISOString(), windows: snapshot.windows, state: current, browser });
  check(`${name}: no visible console window`,
    !snapshot.windows.some((window) => window.visible && /consolewindowclass/i.test(window.class_name || '')),
    snapshot.windows.filter((window) => /consolewindowclass/i.test(window.class_name || '')));
  check(`${name}: no visible autonomous Chromium frame`, !hosted.some((window) => window.autonomous || window.taskbar_eligible), hosted);
  check(`${name}: every visible Chromium frame roots in this app`, hosted.filter((window) => window.visible).every((window) => appRoots.some((parent) => parent.hwnd === window.root)), hosted);
  if (capture && current.browser_profiles.runtime.controlled) {
    let visibility;
    let selected;
    const visibilityDeadline = Date.now() + 3000;
    do {
      selected = (await state()).browser_profiles.runtime.active_target_id;
      visibility = await Promise.all((await inventory()).targets.map(async (target) => ({
        id: target.id, url: target.url,
        state: await evaluate(target.id, 'document.visibilityState'),
      })));
      if (selected && visibility.some((page) => page.id === selected && page.state === 'visible')) break;
      await delay(150);
    } while (Date.now() < visibilityDeadline);
    report.phases.at(-1).page_visibility = visibility;
    report.phases.at(-1).active_target_id = selected;
    check(`${name}: selected CEF target is bound and its Chromium document is visible`,
      selected && visibility.some((page) => page.id === selected && page.state === 'visible'), { selected, visibility });
  }
  if (capture) {
    check(`${name}: actual CEF HWND is visible`, hosted.some((window) => window.visible && window.child));
    let shot;
    let captureAttempt = 0;
    const paintDeadline = Date.now() + 8_000;
    do {
      captureAttempt += 1;
      shot = await probeCommand('capture-screen', { path: path.join(output, `${name}-native-screen-${captureAttempt}.png`) });
      const desktopVerified = shot.capture.screen_path && shot.capture.hit_root_pid === applicationPid
        && shot.capture.screen_fixture_green_pixels > 4_000;
      if (desktopVerified) break;
      await delay(150);
    } while (Date.now() < paintDeadline);
    report.screenshots.push({ phase: name, kind: 'Unobscured native viewport screen pixels; no WM_PRINT or CDP substitution', ...shot.capture });
    check(`${name}: actual desktop shows fixture pixels inside the hosted browser`,
      shot.capture.screen_path && shot.capture.hit_root_pid === applicationPid
        && shot.capture.screen_fixture_green_pixels > 4_000, shot.capture);
  }
}

async function pageAt(url) {
  return until(`hosted page ${url}`, async () => {
    const page = (await inventory()).targets.find((target) => target.url === url);
    if (!page) return undefined;
    const ready = await evaluate(page.id, "document.readyState==='complete' && !!document.querySelector('#fixture-green')");
    return ready && page;
  }, 20_000);
}

async function exerciseLocalToolsMenu() {
  await until('fixture click observer ready', async () => fixtureClickObserverReady);
  for (let turn = 0; turn < 4; turn++) {
    const current = await state();
    // Native titlebar: three 46pt window controls, 4pt gap, two 32pt
    // dock controls, then the centre of the 32pt local-tools button.
    await probeCommand('click-client', {
      x: Math.round((current.viewport.width_points - 222) * current.viewport.pixels_per_point),
      y: Math.round(19 * current.viewport.pixels_per_point),
    });
    await until('local tools menu opens while CEF remains exposed', async () => {
      const runtime = (await state()).browser_profiles.runtime;
      return runtime.local_tools_menu_open && runtime.viewport_visible
        && runtime.presentation_phase === 'visible' && runtime.occlusion_rect_dip?.width > 0;
    });
    await recordPhase(`local-tools-open-${turn}`, true);
    if (turn % 2 === 0) {
      await probeCommand('click-client', {
        x: Math.round((current.viewport.width_points - 30) * current.viewport.pixels_per_point),
        y: Math.round(current.viewport.height_points * 0.65 * current.viewport.pixels_per_point),
      });
    } else {
      await probeCommand('escape');
    }
    await until('local tools menu closes while CEF remains exposed', async () => {
      const runtime = (await state()).browser_profiles.runtime;
      return !runtime.local_tools_menu_open && runtime.viewport_visible
        && runtime.presentation_phase === 'visible' && !runtime.occlusion_rect_dip;
    });
    await recordPhase(`local-tools-closed-${turn}`, true);
    check(`local tools cycle ${turn}: closing click does not activate the page`,
      fixturePageClicks === 0, { page_clicks: fixturePageClicks });
  }
}

async function readAccount(page) {
  return evaluate(page.id, `(async()=>({cookie:await fetch('/whoami',{credentials:'include'}).then(r=>r.text()),documentCookie:document.cookie,localStorage:localStorage.getItem('account-marker')}))()`);
}

async function hashBuild(file) {
  const metadata = await stat(file);
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  report.builds.push({ path: file, bytes: metadata.size, modified_at: metadata.mtime.toISOString(), sha256: hash.digest('hex') });
}

async function launch() {
  const launchedAtMs = Date.now();
  applicationError = '';
  if (shortcut) {
    const escapedShortcut = shortcut.replaceAll("'", "''");
    const command = `$p = Start-Process -FilePath '${escapedShortcut}' -PassThru; if (-not $p) { exit 3 }; Write-Output ('TRACK_CONTENT_LAUNCH_PID=' + $p.Id); $p.WaitForExit(); exit $p.ExitCode`;
    application = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Command', command],
      { env: process.env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'], cwd: root });
    applicationClosed = once(application, 'close');
    applicationExited = once(application, 'exit');
    let launcherOutput = '';
    application.stdout.setEncoding('utf8');
    application.stdout.on('data', (chunk) => { launcherOutput = (launcherOutput + chunk).slice(-4000); });
    releaseLauncher = await registerResourceProcess(application.pid);
    applicationPid = await until('start-menu shortcut launch PID', async () => {
      const match = /TRACK_CONTENT_LAUNCH_PID=(\d+)/.exec(launcherOutput);
      return match ? Number(match[1]) : undefined;
    }, 30_000);
    releaseApplication = await registerResourceProcess(applicationPid);
  } else {
    application = spawn(executable, [], { env: process.env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'], cwd: root });
    applicationClosed = once(application, 'close');
    applicationExited = once(application, 'exit');
    applicationPid = application.pid;
    application.stdout.resume();
    releaseApplication = await registerResourceProcess(applicationPid);
  }
  application.stderr.on('data', (chunk) => { applicationError = (applicationError + chunk.toString()).slice(-32_000); });
  await probeCommand('root', { pid: applicationPid });
  const launched = (await probeCommand('snapshot')).processes.find((entry) => entry.pid === applicationPid);
  check('launch resolves to the expected Desktop executable', launched?.executable && path.resolve(launched.executable).toLowerCase() === executable.toLowerCase(), launched);
  const session = await until('live fixture session', async () => {
    const value = await selectSession(executable);
    return value.process_id === applicationPid || value.pid === applicationPid ? value : undefined;
  }, 90_000);
  sessionId = session.session_id;
  report.processes.push({ pid: applicationPid, session_id: sessionId,
    started_at: new Date(launchedAtMs).toISOString(), live_session_at: new Date().toISOString() });
  process.stdout.write(`GUI fixture ready: PID ${applicationPid}\n`);
}

async function closeNormally(context = 'normal operation') {
  await probeCommand('close');
  const closeDeadline = Date.now() + 30_000;
  const remainingCloseTime = () => Math.max(0, closeDeadline - Date.now());
  const result = await Promise.race([applicationExited, delay(remainingCloseTime()).then(() => undefined)]);
  if (!result) report.failed_close_state = await state().catch((error) => ({ error: error.message }));
  check(`fixture process exits normally after WM_CLOSE (${context})`, Array.isArray(result) && result[0] === 0, result);
  await releaseApplication(); releaseApplication = undefined;
  if (releaseLauncher) { await releaseLauncher(); releaseLauncher = undefined; }
  applicationPid = undefined;
  application = undefined; applicationExited = undefined; sessionId = undefined;
  const shutdown = await until('all closed fixture browser processes exit', async () => {
    const remaining = (await probeCommand('snapshot')).processes.filter((entry) => entry.alive);
    return remaining.length === 0 ? { remaining } : undefined;
  }, remainingCloseTime());
  check(`all fixture browser processes exit within the 30-second graceful-close window (${context})`,
    shutdown.remaining.length === 0, { waited_ms: 30_000 - remainingCloseTime(), ...shutdown });
}

try {
  await withResourceLease({ profile: 'native-cef-window-smoke', memoryMiB: 1536, cpuThreads: 2,
    locks: ['native:cef-window-check', 'native-gui-diagnostic'] }, async () => {
    Object.assign(process.env, resourceLeaseEnvironment(), {
      LOCALAPPDATA: path.join(profile, 'LocalAppData'), APPDATA: path.join(profile, 'Roaming'),
      TRACK_CONTENT_DESKTOP_DATA_DIR: data, TRACK_GUI_PROJECT_STATE: 'empty',
      TRACK_GUI_INITIAL_SCREEN: coldStartScreen, TRACK_GUI_INITIAL_PANEL: coldStartPanel,
      TRACK_GUI_BROWSER_ONLY: '1',
    });
    if (mediaPickerOnly) {
      const fixtureRoot = path.join(profile, 'project');
      await mkdir(path.join(fixtureRoot, '00000999'), { recursive: true });
      await writeFile(path.join(fixtureRoot, 'AGENTS.md'), '# Synthetic browser download fixture\n');
      await writeFile(path.join(fixtureRoot, 'Index.md'), '# Synthetic project registry\n');
      await writeFile(path.join(fixtureRoot, '00000999/Info.md'), '- Identifiant Studio (`projectId`) : fixture-browser-media-destination\n- Titre exact du projet : Fixture navigateur sans médias\n- Identifiant CapCut (`draftId`) : \n- Statut du projet : actif\n');
      process.env.TRACK_CONTENT_PROJECT_ROOT = fixtureRoot;
    }
    try {
      await hashBuild(executable);
      if (mediaPickerOnly) {
        // Only identity metadata are projected into this isolated profile.
        // Downloaded synthetic media never enter the user's Desktop database.
        const listing = await native(executable, ['projects', 'list']);
        const identity = listing.projects.find((project) => !project.archived);
        downloadProjectId = identity?.project_id;
        assert.ok(downloadProjectId, 'one canonical identity is required for the isolated destination test');
        assert.ok(path.resolve(data).startsWith(path.resolve(root, 'work') + path.sep));
        const database = new DatabaseSync(path.join(data, 'track-content.db'));
        try {
          database.prepare(`INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
            VALUES(?,?,?,?,0,'missing',?,?) ON CONFLICT(project_id) DO NOTHING`)
            .run(identity.folder_id, identity.project_id, identity.title, identity.draft_id ?? null, 'a'.repeat(64), Date.now());
          assert.equal(database.prepare('SELECT COUNT(*) AS count FROM projects').get().count, 0);
        } finally { database.close(); }
        report.scope = report.scope.replace('or qualify media downloads.', 'or qualify real-site media downloads.');
        report.scope += ' This run also qualifies a synthetic manual PNG and controlled MP4 download, destination choice, and verified registry-only persistence in the isolated profile; a minimal synthetic identity root and isolated database are used, with no production media written.';

      }
      server = createServer(async (request, response) => {
        const url = new URL(request.url, 'http://127.0.0.1');
        if (holdInitialFixtureLoad && url.pathname === '/fixture' && url.searchParams.has('hold')) {
          initialFixtureLoadStarted = true;
          await initialFixtureLoadGate;
        }
        if (serveMedia(mediaSamples, url.pathname, request, response)) return;
        if (url.pathname === '/picker-video.mp4') {
          if (serveMedia(mediaSamples, '/media/h264-aac.mp4', request, response)) return;
        }
        if (url.pathname === '/controlled-download.mp4') {
          const sample = mediaSamples.find((entry) => entry.name === 'h264-aac.mp4');
          response.writeHead(200, { 'Content-Type': 'video/mp4', 'Content-Disposition': 'attachment; filename="fixture.mp4"', 'Content-Length': sample.bytes.length, 'Cache-Control': 'no-store' });
          response.end(sample.bytes); return;
        }
        if (url.pathname === '/manual-download.png') {
          manualDownloadPageServed = true;
          report.manual_download_requests = (report.manual_download_requests || 0) + 1;
          response.writeHead(200, { 'Content-Type': 'image/png', 'Content-Disposition': 'attachment; filename="fixture.png"', 'Content-Length': downloadMediaPayload.length, 'Cache-Control': 'no-store' });
          response.end(downloadMediaPayload); return;
        }
        if (url.pathname === '/picker-media.png') {
          response.writeHead(200, { 'Content-Type': 'image/png', 'Content-Length': pickerMediaPayload.length, 'Cache-Control': 'no-store' });
          response.end(pickerMediaPayload); return;
        }
        if (url.pathname === '/set') {
          const tag = url.searchParams.get('tag');
          if (!['Personnel', 'Travail'].includes(tag)) { response.writeHead(400).end(); return; }
          response.writeHead(200, { 'Set-Cookie': `embedding_account=${tag}; HttpOnly; SameSite=Lax; Path=/; Max-Age=3600` });
          response.end('written'); return;
        }
        if (url.pathname === '/whoami') { response.writeHead(200, { 'Content-Type': 'text/plain' }); response.end(request.headers.cookie || ''); return; }
        if (url.pathname === '/fixture-click') { fixturePageClicks++; response.writeHead(204).end(); return; }
        if (url.pathname === '/fixture-ready') { fixtureClickObserverReady = true; response.writeHead(204).end(); return; }
        response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
        const interactionProof = primarySelectorOnly
          ? '<div style="position:fixed;left:24px;bottom:24px;width:240px;height:180px;background:rgb(41,147,93);pointer-events:none"></div><script>document.addEventListener("click",()=>fetch("/fixture-click",{method:"POST"}));fetch("/fixture-ready")</script>'
          : '';
        const downloadScript = mediaPickerOnly && !manualDownloadPageServed
          ? '<script>setTimeout(()=>{location.href="/manual-download.png"},3000)</script>' : '';
        if (downloadScript) report.manual_download_script_responses = (report.manual_download_script_responses || 0) + 1;
        response.end('<!doctype html><meta charset="utf-8"><title>Track Content embedding fixture</title><style>html,body{margin:0;background:#f4f6fa;color:#182435;font:18px sans-serif}main{padding:24px}#fixture-green{width:240px;height:180px;background:rgb(41,147,93)}input,button{font:inherit;padding:8px}</style><main><h1>Navigateur réellement intégré</h1><div id="fixture-green"></div><p>Fixture locale synthétique · aucun compte réel</p><input id="query"><button id="popup" onclick="window.open(\'/popup\',\'embedding-popup\',\'width=540,height=360\')">Ouvrir une page</button></main>' + interactionProof + downloadScript);
      });
      server.listen(0, '127.0.0.1'); await once(server, 'listening');
      const origin = `http://127.0.0.1:${server.address().port}`;
      const url = `${origin}/fixture${holdInitialFixtureLoad ? '?hold=1' : ''}`;
      report.fixture_url = url;
      report.browser_session_ids = { personnel: 'default', travail: workSession };
      report.seeded_last_used_profile = workSession;
      // Startup uses the same persistent tab contract as the app, with only
      // loopback content. No external homepage is needed by this fixture.
      await writeFile(path.join(data, 'cef-browser/browser-tabs.json'), JSON.stringify({
        schema_version: 2, pages: Array.from({ length: restoredStartupOnly ? 17 : 1 }, (_, index) =>
          ({ url, session_id: index % 3 === 1 ? workSession : 'default' })), active_index: 0,
      }), { flag: 'wx' });

      probe = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', helper,
        '-Directory', probeDirectory, '-TimeoutSeconds', '600'], { env: process.env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
      probeClosed = once(probe, 'close');
      probe.stdout.resume(); probe.stderr.on('data', (chunk) => { probeError = (probeError + chunk.toString()).slice(-32_000); });
      releaseProbe = await registerResourceProcess(probe.pid);
      report.win_event_hook = await until('WinEvent hooks before GUI launch', async () => JSON.parse(await readFile(path.join(probeDirectory, 'ready.json'), 'utf8')), primarySelectorOnly ? 60_000 : 15_000);
      await launch();
      if (parentLossOnly) {
        const initialState = await state();
        const startupRuntime = initialState.browser_profiles.runtime;
        const startupSnapshot = await probeCommand('snapshot');
        check('Desktop launch keeps the right dock closed and Sites CEF stopped',
          initialState.screen === 'editing-studio' && initialState.studio.main_view === 'montage_video'
            && initialState.panel.tab === 'browser' && initialState.panel.visible === false
            && !startupRuntime.background_requested
            && !startupRuntime.process_alive && !startupRuntime.view_created
            && !startupRuntime.process_id
            && cefProcessesForRoot(startupSnapshot, applicationPid).length === 0,
          { screen: initialState.screen, studio_view: initialState.studio.main_view,
            panel: initialState.panel, runtime: startupRuntime,
            processes: cefProcessesForRoot(startupSnapshot, applicationPid) });
        await run({ action: 'navigate', destination: 'browser' });
        const firstReadyAt = Date.now();
        await until('first explicitly requested browser ready before parent loss', async () => {
          const runtime = (await state()).browser_profiles.runtime;
          return runtime.background_ready && runtime.process_alive && runtime.pages.length > 0
            && runtime.presentation_phase === 'visible';
        }, 90_000);
        const before = await probeCommand('snapshot');
        report.parent_loss_before = before;
        report.first_browser_ready_after_live_session_ms = Date.now() - firstReadyAt;
        report.first_browser_ready_from_launch_ms = Date.now() - Date.parse(report.processes.at(-1).started_at);
        report.resources_before_parent_loss = { system_free_memory_bytes: os.freemem(),
          logical_processors: os.cpus().length,
          fixture_cpu_seconds: before.processes.reduce((sum, entry) => sum + (entry.cpu_seconds || 0), 0) };
        const lostPid = applicationPid;
        const lostAt = Date.now();
        // Kill only the exact ChildProcess created by this fixture, without /T:
        // CEF must recover from losing its owner by itself.
        check('parent fault uses the fixture ChildProcess', !shortcut && application.pid === lostPid);
        application.kill();
        await applicationExited;
        await releaseApplication(); releaseApplication = undefined;
        application = undefined; applicationExited = undefined; sessionId = undefined; applicationPid = undefined;
        const restartAt = Date.now();
        // Relaunch immediately, including the race where the previous helper
        // is still closing and its persistent profile has not been released.
        await launch();
        const restartState = await state();
        const restartSnapshot = await probeCommand('snapshot');
        const restartRuntime = restartState.browser_profiles.runtime;
        check('parent-loss relaunch remains CEF-free on Montage video',
          restartState.screen === 'editing-studio' && restartState.studio.main_view === 'montage_video'
            && !restartRuntime.background_requested && !restartRuntime.process_alive
            && !restartRuntime.view_created && !restartRuntime.process_id
            && cefProcessesForRoot(restartSnapshot, applicationPid).length === 0,
          { screen: restartState.screen, studio_view: restartState.studio.main_view,
            runtime: restartRuntime, processes: cefProcessesForRoot(restartSnapshot, applicationPid) });
        const lostIdentities = new Set(before.processes.map((entry) => `${entry.pid}:${entry.started_ticks}`));
        await until('orphaned CEF descendants exit after parent loss', async () => {
          const snapshot = await probeCommand('snapshot');
          report.parent_loss_last_snapshot = snapshot;
          return snapshot.processes.filter((entry) => lostIdentities.has(`${entry.pid}:${entry.started_ticks}`))
            .every((entry) => !entry.alive);
        }, 25_000);
        report.parent_loss_cleanup_ms = Date.now() - lostAt;
        check('parent loss leaves no live fixture browser', true, report.parent_loss_cleanup_ms);
        await run({ action: 'navigate', destination: 'browser' });
        const restarted = await until('same persistent profile opens after parent loss', async () => {
          const runtime = (await state()).browser_profiles.runtime;
          report.parent_loss_restart_last_runtime = runtime;
          return runtime.background_ready && runtime.process_alive && !runtime.error
            && runtime.presentation_phase === 'visible'
            && runtime.pages.some((page) => page.title === 'Track Content embedding fixture') ? runtime : undefined;
        }, 90_000);
        report.parent_loss_restart_ms = Date.now() - restartAt;
        report.resources_after_restart = { system_free_memory_bytes: os.freemem(),
          processes: (await probeCommand('snapshot')).processes };
        check('persistent tabs survive parent loss', restarted.pages.length > 0, restarted);
        await recordPhase('after-parent-loss', true);
        const localWorkspaces = (await state()).browser_workspaces;
        check('browser-only fixture does not mount unauthenticated Tools documents',
          !localWorkspaces.tools_target_id && !localWorkspaces.tools.session_ready, localWorkspaces);
        report.tools_save_scope = 'Excluded from this isolated browser-only fixture; must be verified separately with the authenticated Desktop session. No save acknowledgement is fabricated.';
        await closeNormally('restart after parent loss');
        return;
      }
      if (primarySelectorOnly) {
        // Cold startup can briefly expire the five-second live heartbeat.
        // Only retry these idempotent navigation requests after that explicit
        // rejection; input clicks below are never replayed.
        const navigateWhenResponsive = (command) => until('responsive fixture navigation', async () => {
          try { await run(command); return true; }
          catch (error) {
            if (/session expirée|Fenêtre Desktop absente/.test(error.message)) return false;
            throw error;
          }
        }, 90_000);
        await navigateWhenResponsive({ action: 'navigate', destination: 'browser' });
        await until('manual fixture browser is exposed', async () => {
          const runtime = (await state()).browser_profiles.runtime;
          return runtime.state === 'running' && runtime.viewport_visible
            && runtime.presentation_phase === 'visible'
            && runtime.pages.some((page) => page.title === 'Track Content embedding fixture');
        }, 90_000);
        await recordPhase('manual', true);
        await navigateWhenResponsive({ action: 'navigate', destination: 'editing-studio' });
        await navigateWhenResponsive({ action: 'panel', tab: 'browser' });
        const dockedBrowser = await until('Sites CEF is hidden outside the Browser screen', async () => {
          const current = await state();
          const runtime = current.browser_profiles.runtime;
          return current.screen === 'editing-studio' && !runtime.viewport_visible
            && runtime.presentation_phase === 'hidden' ? { current, runtime } : undefined;
        });
        const dockedSnapshot = await probeCommand('snapshot');
        const visibleChromeWindows = dockedSnapshot.windows.filter((window) =>
          window.class_name === 'Chrome_WidgetWin_1' && window.visible);
        check('editing Montage video keeps every Sites Chrome HWND hidden',
          visibleChromeWindows.length === 0,
          { state: dockedBrowser.current, visible_chrome_windows: visibleChromeWindows });
        await recordPhase('editing-studio-hidden', false, false);
        await navigateWhenResponsive({ action: 'navigate', destination: 'browser' });
        await until('Browser screen reveals the native CEF viewport', async () =>
          (await state()).browser_profiles.runtime.viewport_visible
            && (await state()).browser_profiles.runtime.presentation_phase === 'visible');
        await recordPhase('browser-return', true);
        report.retired_ui_check = 'The old primary-selector coordinate (90,59) now belongs to the Studio tab strip. That removed control is not claimed as tested; the current titlebar local-tools menu is exercised below.';
        await exerciseLocalToolsMenu();
        await closeNormally();
        return;
      }
      if (mediaPickerOnly) {
        const navigateWhenResponsive = () => until('responsive media-picker fixture navigation', async () => {
          try { await run({ action: 'navigate', destination: 'browser' }); return true; }
          catch (error) {
            if (/session expirée|Fenêtre Desktop absente/.test(error.message)) return false;
            throw error;
          }
        }, 90_000);
        await navigateWhenResponsive();
        await until('manual browser page ready for the picker fixture', async () => {
          const runtime = (await state()).browser_profiles.runtime;
          return !runtime.controlled && runtime.viewport_visible
            && runtime.presentation_phase === 'visible'
            && runtime.pages.some((page) => page.title === 'Track Content embedding fixture');
        }, 90_000);
        const manualReceipts = path.join(data, 'cef-browser/manual-downloads/receipts');
        const waitingDownload = await until('manual download durably waits for a project', async () => {
          const names = await readdir(manualReceipts).catch(() => []);
          for (const name of names.filter((value) => value.endsWith('.json')).reverse()) {
            const receipt = JSON.parse(await readFile(path.join(manualReceipts, name), 'utf8'));
            if (receipt.completed && receipt.project === null) return receipt;
          }
        }, 45_000);
        check('manual projectless download is retained with no fabricated project', waitingDownload.project === null, { id: waitingDownload.id });
        const manualCapture = await probeCommand('capture-screen', { path: path.join(output, 'manual-download-waiting-project.png') });
        report.screenshots.push({ phase: 'manual download awaits project', kind: 'direct native screen', ...manualCapture.capture });
        await until('canonical destination can be selected without business data', async () => {
          try { await run({ action: 'select_project', project_id: downloadProjectId }); return true; }
          catch (error) { if (/dernier registre chargé|relecture asynchrone/.test(error.message)) return false; throw error; }
        }, 30_000);
        const importedDownload = await until('manual download is attached and verified after choosing a project', async () => {
          const database = new DatabaseSync(path.join(data, 'track-content.db'), { readOnly: true });
          try {
            const row = database.prepare('SELECT artifact_json FROM browser_media_artifacts WHERE project_id=?').get(downloadProjectId);
            if (!row) return undefined;
            const artifact = JSON.parse(row.artifact_json);
            const operation = database.prepare('SELECT operation_json FROM browser_media_operations WHERE project_id=?').get(downloadProjectId);
            const report = operation && JSON.parse(operation.operation_json).outputs;
            const nativeRows = database.prepare('SELECT COUNT(*) AS count FROM projects WHERE project_id=?').get(downloadProjectId).count;
            return report?.verified && artifact ? { artifact, report, nativeRows } : undefined;
          } finally { database.close(); }
        }, 45_000);
        const downloadedBytes = await readFile(importedDownload.artifact.storage_ref);
        check('manual download chooses a registry-only destination and persists exact media bytes',
          downloadedBytes.equals(downloadMediaPayload) && importedDownload.nativeRows === 0
            && importedDownload.report.project_id === downloadProjectId,
          { project_id: downloadProjectId, bytes: downloadedBytes.length, native_business_rows: importedDownload.nativeRows });
        await until('manual download releases navigation after verification', async () =>
          !(await state()).browser_profiles.runtime.tab_actions_locked, 15_000);
        await run({ action: 'browser_mode', controlled: true });
        await until('controlled CEF page ready for the picker fixture', async () => {
          const runtime = (await state()).browser_profiles.runtime;
          return runtime.controlled && runtime.ipc_connected && runtime.page_view_attached
            && !runtime.restoring && !runtime.tab_actions_locked;
        }, 45_000);
        const fixturePage = await pageAt(url);
        await qualifyMediaPicker(fixturePage.id, origin);
        report.media_picker_result = { target_id: fixturePage.id, fixture_origin: origin, passed: true };
        await evaluate(fixturePage.id, `(()=>{const a=document.createElement('a');a.href=${JSON.stringify(`${origin}/controlled-download.mp4`)};a.download='fixture.mp4';document.body.append(a);a.click();a.remove();return true})()`, true);
        const importedVideo = await until('controlled download is registered as a verified video', async () => {
          const database = new DatabaseSync(path.join(data, 'track-content.db'), { readOnly: true });
          try {
            const rows = database.prepare('SELECT artifact_json FROM browser_media_artifacts WHERE project_id=?').all(downloadProjectId);
            const artifact = rows.map((row) => JSON.parse(row.artifact_json)).find((entry) => entry.kind === 'video');
            if (!artifact) return undefined;
            const operations = database.prepare('SELECT operation_json FROM browser_media_operations WHERE project_id=?').all(downloadProjectId).map((row) => JSON.parse(row.operation_json));
            const report = operations.map((operation) => operation.outputs).find((item) => item.verified && item.artifacts?.some((entry) => entry.artifact?.artifact_id === artifact.artifact_id));
            return report ? { artifact, report } : undefined;
          } finally { database.close(); }
        }, 45_000);
        const videoBytes = await readFile(importedVideo.artifact.storage_ref);
        check('controlled download persists exact MP4 bytes in the chosen project',
          videoBytes.equals(mediaSamples.find((entry) => entry.name === 'h264-aac.mp4').bytes)
            && importedVideo.report.project_id === downloadProjectId,
          { bytes: videoBytes.length, project_id: downloadProjectId, mime: importedVideo.artifact.mime_type });
        report.video_download_result = { passed: true, bytes: videoBytes.length };
        await until('controlled video download releases navigation', async () =>
          !(await state()).browser_profiles.runtime.tab_actions_locked, 15_000);

        await closeNormally('media picker qualification');
        return;
      }
      const startupCloseState = await state();
      const startupCloseRuntime = startupCloseState.browser_profiles.runtime;
      const startupCloseSnapshot = await probeCommand('snapshot');
      check('startup-close fixture keeps the right dock closed and CEF stopped',
        startupCloseState.screen === 'editing-studio'
          && startupCloseState.studio.main_view === 'montage_video'
          && startupCloseState.panel.tab === 'browser' && startupCloseState.panel.visible === false
          && !startupCloseRuntime.background_requested && !startupCloseRuntime.process_alive
          && !startupCloseRuntime.view_created && !startupCloseRuntime.process_id
          && cefProcessesForRoot(startupCloseSnapshot, applicationPid).length === 0,
        { screen: startupCloseState.screen, studio_view: startupCloseState.studio.main_view,
          panel: startupCloseState.panel,
          runtime: startupCloseRuntime, processes: cefProcessesForRoot(startupCloseSnapshot, applicationPid) });
      await recordPhase('cold-start-no-cef', false, false);
      await closeNormally('without implicit CEF startup');

      // Start a fresh instance for the full window, restore and persistence run.
      process.env.TRACK_GUI_INITIAL_SCREEN = 'home';
      process.env.TRACK_GUI_INITIAL_PANEL = 'agents';
      await launch();
      const startupState = await state();
      const startupRuntime = startupState.browser_profiles.runtime;
      const startupSnapshot = await probeCommand('snapshot');
      check('relaunch also keeps the right dock closed and Sites CEF stopped',
        startupState.screen === 'home' && startupState.panel.tab === 'home'
          && startupState.panel.visible === false
          && !startupRuntime.background_requested && !startupRuntime.process_alive
          && !startupRuntime.view_created && !startupRuntime.process_id
          && cefProcessesForRoot(startupSnapshot, applicationPid).length === 0,
        { screen: startupState.screen, panel: startupState.panel,
          runtime: startupRuntime, processes: cefProcessesForRoot(startupSnapshot, applicationPid) });
      const startupNoCef = startupSnapshot;
      await recordPhase('startup', false, false);
      await run({ action: 'navigate', destination: 'browser' });
      await until('browser profile catalog', async () => (await state()).browser_profiles.sessions.length === 2);
      if (holdInitialFixtureLoad) {
        await until('first fixture response is held before its initial main-frame load ends',
          async () => initialFixtureLoadStarted, 90_000);
        const preparing = await until('CEF remains in Preparing while the first page response is held', async () => {
          const runtime = (await state()).browser_profiles.runtime;
          return runtime.process_alive && runtime.view_created && runtime.presentation_phase === 'preparing'
            ? runtime : undefined;
        }, 45_000);
        const preparingSnapshot = await probeCommand('snapshot');
        const preparingPids = new Set(preparingSnapshot.processes
          .filter((entry) => entry.pid !== applicationPid).map((entry) => entry.pid));
        const preparingVisibleChrome = preparingSnapshot.windows.filter((window) =>
          preparingPids.has(window.pid) && window.class_name === 'Chrome_WidgetWin_1' && window.visible);
        check('no Chrome HWND becomes visible before the first main-frame load completes',
          preparingVisibleChrome.length === 0,
          { runtime: preparing, visible_chrome_windows: preparingVisibleChrome });
        await run({ action: 'navigate', destination: 'home' });
        const hiddenDuringLoad = await until('leaving Browser hides CEF while its first load is still pending', async () => {
          const current = await state();
          const runtime = current.browser_profiles.runtime;
          return current.screen === 'home' && !runtime.viewport_visible
            && runtime.presentation_phase === 'hidden' ? { current, runtime } : undefined;
        });
        const hiddenSnapshot = await probeCommand('snapshot');
        const hiddenPids = new Set(hiddenSnapshot.processes
          .filter((entry) => entry.pid !== applicationPid).map((entry) => entry.pid));
        const hiddenVisibleChrome = hiddenSnapshot.windows.filter((window) =>
          hiddenPids.has(window.pid) && window.class_name === 'Chrome_WidgetWin_1' && window.visible);
        check('Home has no visible CEF Chrome HWND during the pending first load',
          hiddenVisibleChrome.length === 0,
          { state: hiddenDuringLoad.current, visible_chrome_windows: hiddenVisibleChrome });
        await recordPhase('home-loading-hidden', false, false);
        await run({ action: 'navigate', destination: 'browser' });
        await until('returning to Browser keeps the incomplete page in Preparing', async () => {
          const runtime = (await state()).browser_profiles.runtime;
          return runtime.viewport_visible && runtime.presentation_phase === 'preparing' ? runtime : undefined;
        });
        releaseInitialFixtureLoad();
      }
      await until('initial Browser page reaches visible after main-frame load end', async () => {
        const runtime = (await state()).browser_profiles.runtime;
        return runtime.presentation_phase === 'visible' && runtime.viewport_visible
          && runtime.pages.some((page) => page.title === 'Track Content embedding fixture');
      }, 90_000);
      const firstExplicitBrowserSnapshot = await probeCommand('snapshot');
      const runtimeRoot = (await state()).browser_profiles.runtime.runtime_identity?.root?.replace(/^\\\\\?\\/, '');
      const executableDirectory = path.dirname(executable);
      const hasPublishedBundle = await stat(path.join(executableDirectory, 'bundle.json'))
        .then(() => true, () => false);
      let expectedRuntimeRoot = path.join(executableDirectory, 'runtime/cef/154.0.34');
      if (!hasPublishedBundle) {
        for (let ancestor = executableDirectory; ; ancestor = path.dirname(ancestor)) {
          const sourceRuntime = path.join(ancestor, 'browser-runtime/Cargo.toml');
          if (await stat(sourceRuntime).then(() => true, () => false)) {
            expectedRuntimeRoot = path.join(ancestor, 'runtime/cef/154.0.34');
            break;
          }
          if (path.dirname(ancestor) === ancestor) break;
        }
      }
      check(hasPublishedBundle
        ? 'published Desktop loads the immutable runtime from its own bundle'
        : 'development Desktop loads the source CEF runtime',
        runtimeRoot && path.resolve(runtimeRoot).toLowerCase()
          === path.resolve(expectedRuntimeRoot).toLowerCase(),
        (await state()).browser_profiles.runtime.runtime_identity);
      report.explicit_browser_start = {
        process_id: (await state()).browser_profiles.runtime.process_id,
        startup_processes: startupNoCef.processes,
        first_visible_snapshot: firstExplicitBrowserSnapshot.foreground,
      };
      check('explicit Browser entry does not transfer foreground focus to CEF',
        firstExplicitBrowserSnapshot.foreground.pid !== (await state()).browser_profiles.runtime.process_id,
        firstExplicitBrowserSnapshot.foreground);
      let lastManualBrowserState;
      let lastManualDiagnosticAt = 0;
      await until('manual browser viewport ready', async () => {
        const current = await state();
        const runtime = current.browser_profiles.runtime;
        lastManualBrowserState = {
          screen: current.screen,
          panel: current.panel,
          error: current.error,
          runtime,
        };
        report.manual_browser_last_state = lastManualBrowserState;
        if (Date.now() - lastManualDiagnosticAt >= 1000) {
          lastManualDiagnosticAt = Date.now();
          await writeFile(path.join(output, 'manual-browser-state.json'), JSON.stringify(lastManualBrowserState, null, 2));
        }
        return !runtime.controlled && runtime.state === 'running' && runtime.view_created
          && runtime.page_view_attached && runtime.viewport_visible && !runtime.restoring
          && runtime.pages.some((page) => page.title === 'Track Content embedding fixture');
      }, 45_000);
      check('explicit Browser entry starts one live CEF process',
        (await state()).browser_profiles.runtime.process_alive
          && (await state()).browser_profiles.runtime.process_id,
        (await state()).browser_profiles.runtime);
      await until('manual browser mode confirmed before media control', async () =>
        (await cdpStatus()).connection_status === 'manual_browser', 20_000);
      await recordPhase('manual', true);
      if (restoredStartupOnly) {
        check('large persisted catalog restores all seventeen manual pages',
          (await state()).browser_profiles.runtime.pages.length === 17);
        await closeNormally();
        return;
      }

      // The everyday flow is to sign in with the manual browser, then enable
      // media selection control without changing profiles or losing tabs.
      await run({ action: 'browser_mode', controlled: true });
      await until('controlled mode starts after manual sign-in', async () => {
        const runtime = (await state()).browser_profiles.runtime;
        return runtime.controlled && runtime.state === 'running' && runtime.ipc_connected
          && runtime.page_view_attached && !runtime.restoring && !runtime.tab_actions_locked;
      }, 45_000);
      await recordPhase('controlled', true);
      const initialRestored = await until('manual-started saved tab is available to media control', async () => {
        const pages = (await inventory()).targets.filter((target) => target.url === url);
        return pages.length === 1 && pages[0];
      }, 20_000);
      check('manual-started saved tab survives the controlled selection mode', initialRestored.url === url, initialRestored);
      let personnel = await pageAt(url);
      report.media_qualification = await qualifyMedia(mediaSamples, evaluate, personnel.id);
      await writeFile(path.join(output, 'media-qualification.json'), JSON.stringify(report.media_qualification, null, 2));
      // Browser lifecycle and media support have independent verdicts. A green
      // lifecycle report must never be presented as H.264/AAC qualification.
      await evaluate(personnel.id, "fetch('/set?tag=Personnel',{credentials:'include'}).then(()=>{localStorage.setItem('account-marker','Personnel');return true})");
      await recordPhase('personnel', true);
      report.screenshots.push(await screenshot(executable, 'chrome_sites', path.join(output, 'personnel-cdp.png'), personnel.id));

      // A scripted click without a CDP user gesture can be blocked by Chromium's
      // popup policy. This grants gesture semantics to this one synthetic action;
      // it does not represent a physical mouse click or human authorization.
      report.popup_trigger = { method: 'Runtime.evaluate', user_gesture: true, physical_input: false };
      await call(executable, { surface: 'chrome_sites', target_id: personnel.id, method: 'Runtime.evaluate',
        params: { expression: "document.querySelector('#popup').click();true", returnByValue: true, userGesture: true } });
      const popup = await pageAt(`${origin}/popup`);
      report.screenshots.push(await screenshot(executable, 'chrome_sites', path.join(output, 'popup-cdp.png'), popup.id));
      await recordPhase('popup', true);
      await run({ action: 'browser_navigate_in_session', url, browser_session_id: workSession });
      const travail = await until('distinct Travail target', async () => {
        const candidates = (await inventory()).targets.filter((target) => target.url === url && target.id !== personnel.id);
        return candidates.length === 1 && candidates[0];
      });
      await evaluate(travail.id, "fetch('/set?tag=Travail',{credentials:'include'}).then(()=>{localStorage.setItem('account-marker','Travail');return true})");
      const firstPersonnel = await readAccount(personnel), firstTravail = await readAccount(travail);
      check('Personnel and Travail isolate same-origin HttpOnly cookie and localStorage',
        firstPersonnel.cookie === 'embedding_account=Personnel' && firstPersonnel.documentCookie === '' && firstPersonnel.localStorage === 'Personnel'
        && firstTravail.cookie === 'embedding_account=Travail' && firstTravail.documentCookie === '' && firstTravail.localStorage === 'Travail', { personnel: firstPersonnel, travail: firstTravail });
      report.screenshots.push(await screenshot(executable, 'chrome_sites', path.join(output, 'travail-cdp.png'), travail.id));
      await recordPhase('travail', true);

      // Exercise the existing native egui input route while the browser is hidden.
      await run({ action: 'navigate', destination: 'home' });
      await run({ action: 'panel', tab: 'agents' });
      const controls = await until('native composer rectangles', async () => {
        const value = (await state()).conversation_controls;
        return value?.request?.[2] > value?.request?.[0] && value.request[3] > value.request[1] && value;
      });
      const rect = controls.request;
      await run({ action: 'input', expected_destination: 'home', event: { type: 'click', x: (rect[0] + rect[2]) / 2, y: (rect[1] + rect[3]) / 2 } });
      await run({ action: 'input', expected_destination: 'home', event: { type: 'text', text: 'Fixture de contrôle de synchronisation.' } });
      check('native egui input remains responsive after CEF transitions', (await state()).conversation_controls.can_send);
      await recordPhase('home-hidden');
      await run({ action: 'navigate', destination: 'browser' });
      await until('browser visible after native workspace change', async () => (await cdpStatus()).embedding?.visible);
      const returnedPage = await pageAt(url);
      report.workspace_return_cdp = await evaluate(returnedPage.id,
        "({ready:document.readyState,text:document.body.innerText,green:!!document.querySelector('#fixture-green'),background:getComputedStyle(document.querySelector('#fixture-green')).backgroundColor})");
      await recordPhase('workspace-return', true);

      await probeCommand('minimize');
      await until('fixture app minimized', async () => (await probeCommand('minimized')).minimized);
      await until('CEF viewport hides with the minimized parent', async () => {
        const runtime = (await state()).browser_profiles.runtime;
        return runtime.presentation_phase === 'hidden' && !runtime.viewport_visible;
      });
      const minimizedSnapshot = await probeCommand('snapshot');
      const minimizedChrome = minimizedSnapshot.windows.filter((window) =>
        window.class_name === 'Chrome_WidgetWin_1' && window.visible);
      check('minimized parent has no visible CEF Chrome HWND', minimizedChrome.length === 0,
        { runtime: (await state()).browser_profiles.runtime, visible_chrome_windows: minimizedChrome });
      await recordPhase('minimized');
      await probeCommand('restore');
      await until('fixture app restored', async () => !(await probeCommand('minimized')).minimized);
      const restoredPage = await pageAt(url);
      report.restored_page_cdp = await evaluate(restoredPage.id,
        "({ready:document.readyState,green:!!document.querySelector('#fixture-green'),background:getComputedStyle(document.querySelector('#fixture-green')).backgroundColor})");
      await recordPhase('restored', true);
      const beforeClose = await state();
      report.before_relaunch = beforeClose.browser_profiles;
      await closeNormally();
      report.saved_tabs_after_close = await savedTabsSnapshot();

      // Force the persisted state observed in the user's recording again after
      // real cookies/localStorage have been written, while Chromium is closed.
      const localStatePath = path.join(cefProfile, 'Local State');
      const localState = JSON.parse(await readFile(localStatePath, 'utf8'));
      localState.profile.last_used = workSession;
      await writeFile(localStatePath, JSON.stringify(localState));

      // Same fixture profile and origin; no manually copied cookies or databases.
      await launch();
      await run({ action: 'browser_mode', controlled: true });
      await run({ action: 'navigate', destination: 'browser' });
      let lastRelaunchDiagnosticAt = 0;
      await until('controlled browser startup after relaunch', async () => {
        const runtime = (await state()).browser_profiles.runtime;
        report.relaunch_last_state = runtime;
        if (Date.now() - lastRelaunchDiagnosticAt >= 1000) {
          lastRelaunchDiagnosticAt = Date.now();
          await writeFile(path.join(output, 'relaunch-state.json'), JSON.stringify(runtime, null, 2));
        }
        return runtime.state === 'running' && runtime.controlled && runtime.ipc_connected
          && runtime.page_view_attached && !runtime.restoring && !runtime.tab_actions_locked;
      }, 150_000); // A diagnostics build rehashes the large immutable runtime on each GUI launch.
      report.saved_tabs_after_relaunch_startup = await savedTabsSnapshot();
      const restored = await until('restored persisted tabs after relaunch', async () => {
        const targetsNow = (await inventory()).targets;
        report.last_relaunch_targets = targetsNow.map(({ id, url: targetUrl, title, type }) => ({ id, url: targetUrl, title, type }));
        const pages = targetsNow.filter((target) => target.url === url);
        return pages.length === 2 && pages;
      }, 20_000);
      const accounts = await Promise.all(restored.map(readAccount));
      check('isolated sessions and persistent cookies survive GUI relaunch',
        accounts.some((entry) => entry.cookie === 'embedding_account=Personnel' && entry.localStorage === 'Personnel')
        && accounts.some((entry) => entry.cookie === 'embedding_account=Travail' && entry.localStorage === 'Travail'), accounts);
      const afterClose = (await state()).browser_profiles;
      check('active browser workspace survives GUI relaunch', afterClose.active_session_id === beforeClose.browser_profiles.active_session_id,
        { before: beforeClose.browser_profiles.active_session_id, after: afterClose.active_session_id });
      await recordPhase('relaunch', true);
      // Real native rail clicks, with fixed fixture geometry verified below.
      // This exercises CEF ActivatePage, not DevTools Page.bringToFront.
      const geometry = (await state()).viewport;
      check('rail regression runs in its observed 1280x820 fixture layout',
        geometry.width_points === 1280 && geometry.height_points === 820, geometry);
      // The rail contains only the selected session, whereas the runtime page
      // inventory includes all profiles. Exercise the two restored Personnel
      // pages plus a new page; never click an invisible Travail row by index.
      await run({ action: 'browser_navigate_in_session', url, browser_session_id: 'default' });
      await until('Personnel session selected with a new page', async () => {
        const profiles = (await state()).browser_profiles;
        return profiles.active_session_id === 'default'
          && profiles.runtime.pages.filter((page) => page.session_id === 'default').length === 3;
      });
      const restoredOrder = (await state()).browser_profiles.runtime.pages
        .filter((page) => page.session_id === 'default').map((page) => page.page_id);
      report.rail_layout_snapshot = await run({ action: 'snapshot' });
      await writeFile(path.join(output, 'rail-layout-snapshot.json'), JSON.stringify(report.rail_layout_snapshot, null, 2));
      for (let turn = 0; turn < 9; turn++) {
        const index = turn % restoredOrder.length;
        await run({ action: 'input', expected_destination: 'browser',
          event: { type: 'click', x: 90, y: 279 + 40 * index } });
        await until(`rail selects restored page ${index}`, async () => {
          const runtime = (await state()).browser_profiles.runtime;
          return runtime.active_page_id === restoredOrder[index] && runtime.presentation_phase === 'visible';
        });
        await recordPhase(`rail-${turn}`, true);
        await until('media controller is bound to the selected CEF target', async () => {
          const runtime = (await state()).browser_profiles.runtime;
          return runtime.controller_connected && runtime.controller_target_id === runtime.active_target_id
            && !runtime.controller_error;
        });
      }
      await run({ action: 'navigate', destination: 'editing-studio' });
      await run({ action: 'panel', tab: 'browser' });
      const editingHidden = await until('Editing Studio keeps the Sites browser hidden', async () => {
        const current = await state();
        const runtime = current.browser_profiles.runtime;
        return current.screen === 'editing-studio' && runtime.presentation_phase === 'hidden'
          && !runtime.viewport_visible ? { current, runtime } : undefined;
      });
      const editingSnapshot = await probeCommand('snapshot');
      const editingVisibleChrome = editingSnapshot.windows.filter((window) =>
        window.class_name === 'Chrome_WidgetWin_1' && window.visible);
      check('Editing Studio exposes no Sites Chrome HWND, including the docked Browser panel',
        editingVisibleChrome.length === 0,
        { state: editingHidden.current, visible_chrome_windows: editingVisibleChrome });
      await recordPhase('editing-studio-hidden', false, false);
      await run({ action: 'navigate', destination: 'browser' });
      await until('Browser screen reveals CEF after leaving Editing Studio', async () => {
        const runtime = (await state()).browser_profiles.runtime;
        return runtime.viewport_visible && runtime.presentation_phase === 'visible';
      });
      await recordPhase('browser-return', true);
      await exerciseLocalToolsMenu();
      await closeNormally();
      await delay(500);
    } finally {
      // Graceful WM_CLOSE first, then only birth-time-verified fixture descendants.
      if (application?.exitCode === null) {
        await probeCommand('close').catch((error) => { report.cleanup_close_error = error.message; });
        await Promise.race([applicationClosed, delay(6000)]).catch(() => undefined);
      }
      if (probe?.exitCode === null) {
        const owned = await probeCommand('snapshot').catch(() => undefined);
        report.owned_processes = owned?.processes;
        const cleanup = await probeCommand('cleanup').catch((error) => ({ error: error.message }));
        report.cleanup = cleanup;
        await probeCommand('stop').catch(() => undefined);
        await Promise.race([probeClosed, delay(3000)]).catch(() => undefined);
        if (probe.exitCode === null) probe.kill();
      }
      if (application?.exitCode === null) application.kill(); // Exact ChildProcess handle spawned by this fixture.
      if (releaseApplication) await releaseApplication();
      if (releaseLauncher) await releaseLauncher();
      if (releaseProbe) await releaseProbe();
      if (server) await new Promise((resolve) => server.close(resolve));
      report.probe_stderr = probeError;
      report.gui_stderr = applicationError;
    }
  }, { waitTimeoutMs: 30_000, onWaiting: () => process.stdout.write('Waiting for native GUI/CEF scheduler locks…\n') });
} catch (error) { failure = error; report.error = error.stack; if (error.receipt) report.failed_receipt = error.receipt; }

try {
  const owned = JSON.parse(await readFile(path.join(probeDirectory, 'owned-processes.json'), 'utf8'));
  const fixturePids = new Set(owned.map((entry) => entry.pid));
  const observations = (await readFile(path.join(probeDirectory, 'window-events.ndjson'), 'utf8')).trim().split('\n').filter(Boolean).map((line) => JSON.parse(line))
    .filter((entry) => fixturePids.has(entry.pid) || entry.ancestry.some((pid) => report.processes.some((process) => process.pid === pid)));
  // Chrome download notifications are small, captionless WS_POPUP tool windows
  // owned by its embedded browser. They have no taskbar entry and are distinct
  // from the autonomous application frames this lifecycle probe guards against.
  const ownedToolPopup = (entry) => mediaPickerOnly && entry.class_name === 'Chrome_WidgetWin_1'
    && !entry.taskbar_eligible && entry.owner > 0 && entry.parent === entry.owner
    && (entry.ex_style & 0x80) !== 0 && (entry.style & 0x80000000) !== 0
    && (entry.style & 0x00c00000) === 0 && entry.width > 0 && entry.width <= 500
    && entry.height > 0 && entry.height <= 240;
  const toolPopups = observations.filter(ownedToolPopup);
  const violations = observations.filter((entry) => (entry.autonomous || entry.taskbar_eligible) && !ownedToolPopup(entry));
  report.window_monitor = { hooks_installed_before_launch: true, observation_count: observations.length,
    event_observation_count: observations.filter((entry) => entry.source.startsWith('WinEvent:')).length,
    violations, owned_tool_popups: toolPopups, owned_processes: owned, retained_events: path.join(probeDirectory, 'window-events.ndjson') };
  report.window_monitor.callback_errors = (await readFile(path.join(probeDirectory, 'callback-errors.ndjson'), 'utf8')).trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
  const runtime = owned.find((entry) => path.basename(entry.executable).toLowerCase() === 'track-content-browser.exe');
  if (runtime) {
    await hashBuild(runtime.executable);
    await hashBuild(path.join(path.dirname(runtime.executable), 'track-content-browser.dll'));
  }
  check('WinEvent and polling monitor observed the fixture Chromium', observations.length > 0 && report.window_monitor.event_observation_count > 0);
  check('Win32 callbacks and deferred inspections completed without exceptions', report.window_monitor.callback_errors.length === 0, report.window_monitor.callback_errors);
  check('no visible autonomous/taskbar-eligible Chromium frame observed across the entire run', violations.length === 0, violations);
  check('normal shutdown leaves no fixture descendant to forcibly terminate', !report.cleanup?.error && (report.cleanup?.killed_pids || []).length === 0, report.cleanup);
} catch (error) { failure ||= error; report.monitor_error = error.stack; }
report.completed_at = new Date().toISOString();
report.passed = !failure;
report.verdicts = { browser_lifecycle: !failure, inline_media: report.media_qualification?.passed ?? null };
await writeFile(path.join(output, 'report.json'), JSON.stringify(report, null, 2), { flag: 'wx' });
process.stdout.write(`${JSON.stringify({ ok: !failure, verdicts: report.verdicts, checks: report.checks.length, passed: report.checks.filter((entry) => entry.passed).length, report: path.join(output, 'report.json') })}\n`);
if (failure) { process.stderr.write(`${failure.stack}\n`); process.exitCode = 1; }
