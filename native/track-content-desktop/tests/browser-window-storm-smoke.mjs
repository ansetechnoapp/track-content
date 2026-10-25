// Real Desktop/CEF lifecycle smoke for Chromium HWND and helper-process storms.
// Usage: node tests/browser-window-storm-smoke.mjs <absolute-exe> <new-output-dir> [--baseline]
// The script never compiles, copies, or edits project sources. It uses one
// synthetic Desktop profile and the existing Win32 probe for fixture ownership.
// Both local helpers receive one verified fault; no web save acknowledgement is mocked.
import { spawn, spawnSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { appendFile, access, mkdir, readFile, readdir, realpath, rename, rm, stat, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { once } from 'node:events';
import { DatabaseSync } from 'node:sqlite';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { findExecutable, native, selectSession, submit } from '../agent-control/core.mjs';
import { targets } from '../agent-control/cdp.mjs';
import { inspectProbeEvidence } from './helpers/browser-storm-evidence.mjs';
import { withResourceLease, resourceLeaseEnvironment, registerResourceProcess } from '../../../tools/resource-scheduler.mjs';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const helper = fileURLToPath(new URL('./helpers/browser-window-probe.ps1', import.meta.url));
const args = process.argv.slice(2);
const baseline = args.includes('--baseline');
const positional = args.filter((value) => value !== '--baseline');
const [executableArgument, outputArgument] = positional;
if (positional.length !== 2) throw new Error('Usage: node tests/browser-window-storm-smoke.mjs <absolute-exe> <new-output-dir> [--baseline]');
if (process.platform !== 'win32') throw new Error('This regression requires Windows and the real embedded CEF runtime.');
if (!path.isAbsolute(executableArgument || '') || !path.isAbsolute(outputArgument || '')) {
  throw new Error('Provide an absolute Desktop executable path and a new absolute report directory.');
}

const executable = path.resolve(await findExecutable(path.resolve(executableArgument)));
const output = path.resolve(outputArgument);
if (path.basename(executable).toLowerCase() !== 'track-content-desktop.exe') throw new Error('The executable must be the real track-content-desktop.exe.');
await mkdir(output); // Refuse to overwrite evidence from an earlier run.
const fixtureRoot = path.join(root, 'work', 'browser-window-storm-fixtures');
await mkdir(fixtureRoot, { recursive: true });
const profile = path.join(fixtureRoot, randomUUID());
const data = path.join(profile, 'LocalAppData', 'TrackContent', 'Desktop');
const cefProfile = path.join(data, 'hyperframes-studio-cef-profile');
const attemptsDirectory = path.join(cefProfile, 'attempt-logs');
const probeDirectory = path.join(output, 'win32');
const savedEnvironment = { ...process.env };
const report = {
  schema_version: 1,
  started_at: new Date().toISOString(),
  executable,
  output,
  profile,
  baseline,
  project_sources_read_only: true,
  checks: [],
  defects: [],
  receipts: [],
  samples: { startup: [], before_failure: [], after_failure: [] },
  process_identities: [],
  limits: { startup_wait_ms: 90_000, before_failure_observation_ms: 5_000, after_failure_observation_ms: 15_000, max_fixture_processes: 32, max_visible_top_level_chrome_windows: 4 },
  scope: 'Real Desktop executable with an isolated synthetic profile; canonical project sources are read-only. The exact verified Tools and HyperFrames CEF helpers each receive one fault. Native navigation, failure latches and closing after those faults are tested; the authenticated Tools save workflow is separate. The existing Win32 probe owns fixture cleanup.',
};

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const psQuote = (value) => `'${String(value).replaceAll("'", "''")}'`;
const check = (name, passed, detail) => {
  const entry = { name, passed: Boolean(passed), observed_at: new Date().toISOString(), ...(detail === undefined ? {} : { detail }) };
  report.checks.push(entry);
  if (!entry.passed) throw new Error(`${name}${detail === undefined ? '' : `: ${JSON.stringify(detail)}`}`);
};
const behaviorCheck = (name, passed, detail) => {
  const entry = { name, passed: Boolean(passed), observed_at: new Date().toISOString(), ...(detail === undefined ? {} : { detail }) };
  report.checks.push(entry);
  if (!entry.passed) {
    report.defects.push(entry);
    if (!baseline) throw new Error(`${name}${detail === undefined ? '' : `: ${JSON.stringify(detail)}`}`);
  }
};

class SafetyLimitError extends Error {
  constructor(message, detail) { super(message); this.name = 'SafetyLimitError'; this.detail = detail; }
}

let failure;
let safetyAbort;
let probe;
let probeClosed;
let releaseProbe;
let application;
let applicationClosed;
let releaseApplication;
let applicationPid;
let sessionId;
let server;
let seedUrl;
let project;
let expectedProjectPort;
let probeStderr = '';
let appStderr = '';
let latestSnapshot;
let runtimeHelper;
const helperMetadataCache = new Map();
let maxProcessCount = 0;
let maxVisibleTopLevelWindows = 0;
let baselineAttemptCount;
let postCrashAttemptCount;
let postCrashHelperPids = new Set();
let preFailureHelperPids = new Set();
let preFailureHelperCount = 0;
let postCrashCdpAvailable = false;
let runtimeEndpointBeforeFailure;

async function until(description, callback, timeoutMs, allowClosedApplication = false) {
  const end = Date.now() + timeoutMs;
  let lastError;
  while (Date.now() < end) {
    try {
      const value = await callback();
      if (value) return value;
    } catch (error) {
      if (error instanceof SafetyLimitError) throw error;
      lastError = error;
    }
    if (!allowClosedApplication && application && application.exitCode !== null) {
      throw new Error(`Desktop exited before ${description}: ${application.exitCode}; ${appStderr}`);
    }
    await delay(200);
  }
  throw new Error(`Timed out waiting for ${description}${lastError ? `: ${lastError.message}` : ''}.`);
}

async function probeCommand(action, extra = {}, timeoutMs = 12_000) {
  const id = randomUUID();
  const temporary = path.join(probeDirectory, `${id}.tmp`);
  await writeFile(temporary, JSON.stringify({ id, action, ...extra }), { flag: 'wx' });
  await rename(temporary, path.join(probeDirectory, `${id}.request.json`));
  const end = Date.now() + timeoutMs;
  let result;
  while (Date.now() < end) {
    try { result = JSON.parse(await readFile(path.join(probeDirectory, `${id}.result.json`), 'utf8')); break; }
    catch (error) {
      if (error.code !== 'ENOENT' && !(error instanceof SyntaxError)) throw error;
    }
    await delay(50);
  }
  if (!result) throw new Error(`Win32 probe timed out on ${action}.`);
  if (!result.ok) throw new Error(`Win32 ${action}: ${result.error}`);
  return result;
}

async function state() {
  return (await selectSession(executable, sessionId)).state;
}

async function run(command) {
  const receipt = await submit(executable, { command }, { sessionId, agentId: 'browser-window-storm-smoke' });
  report.receipts.push({ action: command.action, status: receipt.status, request_id: receipt.request_id });
  return receipt;
}

async function resolveCanonicalProject() {
  report.registry_sync = await native(executable, ['projects', 'sync'], { timeoutMs: 180_000 });
  const projects = [];
  let offset = 0;
  let synchronization;
  do {
    const page = await native(executable, ['projects', 'list', String(offset), '100']);
    synchronization = page.synchronization;
    projects.push(...(page.projects || []));
    offset = page.next_offset;
  } while (offset !== null && offset !== undefined);
  check('canonical project registry synchronization is verified', synchronization?.verified === true, synchronization);

  const eligible = [];
  for (const entry of projects) {
    if (entry.archived || !/^\d{8}$/.test(entry.folder_id || '') || !entry.project_id) continue;
    const projectRoot = path.resolve(root, 'project', entry.folder_id);
    const indexFile = path.resolve(projectRoot, 'production', 'hyperframes', 'index.html');
    const relative = path.relative(path.resolve(root, 'project'), indexFile);
    if (relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) continue;
    try {
      const info = await stat(indexFile);
      if (info.isFile()) eligible.push({ ...entry, project_root: projectRoot, hyperframes_index: indexFile });
    } catch (error) { if (error.code !== 'ENOENT') throw error; }
  }
  project = eligible.find((entry) => entry.folder_id === '00000009') || eligible[0];
  check('an existing canonical project already has production/hyperframes/index.html', Boolean(project), {
    candidate_folders: eligible.map((entry) => entry.folder_id), preferred_folder: '00000009',
  });
  expectedProjectPort = 13_002 + Number(project.folder_id);
  check('canonical project maps to a valid local HyperFrames port', Number.isInteger(expectedProjectPort) && expectedProjectPort < 65_536, {
    folder_id: project.folder_id, port: expectedProjectPort,
  });
  report.project = {
    folder_id: project.folder_id,
    project_id: project.project_id,
    title: project.title,
    hyperframes_index: project.hyperframes_index,
    source_files_opened: false,
  };
}

async function initializeSyntheticRegistryRoot() {
  const databasePath = path.join(data, 'track-content.db');
  await mkdir(data, { recursive: true });
  // An existing empty SQLite prevents Desktop's normal legacy-profile import.
  // The fixture must never inherit the user's projects or settings database.
  await writeFile(databasePath, Buffer.alloc(0), { flag: 'wx' });
  // Let the native database layer create its current schema and perform its
  // normal migrations first. The initial audit can only be unverified because
  // this disposable SQLite profile has not yet been associated with project/.
  const bootstrap = await native(executable, ['projects', 'list', '0', '1']);
  const canonicalRoot = await realpath(path.join(root, 'project'));
  const database = new DatabaseSync(databasePath);
  try {
    const table = database.prepare("SELECT 1 AS present FROM sqlite_master WHERE type='table' AND name='app_settings'").get();
    if (!table?.present) throw new Error('The native CLI did not create the expected app_settings table.');
    database.exec('BEGIN IMMEDIATE');
    try {
      const existing = database.prepare("SELECT value_json FROM app_settings WHERE setting_key='canonical_project_root'").get();
      if (existing) {
        const configured = JSON.parse(existing.value_json);
        if (typeof configured !== 'string' || path.toNamespacedPath(path.resolve(configured)).toLowerCase() !== path.toNamespacedPath(path.resolve(canonicalRoot)).toLowerCase()) {
          throw new Error(`The synthetic profile already names a different canonical project root: ${JSON.stringify({ configured, canonicalRoot })}`);
        }
      }
      database.prepare(`
        INSERT INTO app_settings(setting_key, value_json, updated_at_ms)
        VALUES('canonical_project_root', ?, ?)
        ON CONFLICT(setting_key) DO UPDATE SET value_json=excluded.value_json, updated_at_ms=excluded.updated_at_ms
      `).run(JSON.stringify(canonicalRoot), Date.now());
      database.exec('COMMIT');
    } catch (error) {
      database.exec('ROLLBACK');
      throw error;
    }
    const configured = database.prepare("SELECT value_json FROM app_settings WHERE setting_key='canonical_project_root'").get();
    if (!configured || JSON.parse(configured.value_json) !== canonicalRoot) {
      throw new Error('The synthetic canonical project root did not persist exactly.');
    }
  } finally {
    database.close();
  }
  report.synthetic_registry_setup = {
    schema_initialized_by: 'native projects list 0 1',
    initial_unverified_project_count: bootstrap.total,
    sqlite_path: databasePath,
    configured_setting: 'canonical_project_root',
    canonical_root: canonicalRoot,
    identity_rows_injected: false,
  };
}

async function startLoopbackSeed() {
  const seed = randomUUID();
  server = createServer((request, response) => {
    const url = new URL(request.url, 'http://127.0.0.1');
    if (url.pathname !== `/seed/${seed}`) { response.writeHead(404).end('Not found'); return; }
    response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
    response.end(`<!doctype html><meta charset="utf-8"><title>Window storm ${seed}</title><main id="storm-fixture">Synthetic loopback seed ${seed}</main>`);
  });
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  seedUrl = `http://127.0.0.1:${server.address().port}/seed/${seed}`;
  await mkdir(path.join(data, 'cef-browser'), { recursive: true });
  await writeFile(path.join(data, 'cef-browser', 'browser-tabs.json'), JSON.stringify({
    schema_version: 2,
    pages: [{ url: seedUrl, session_id: 'default' }],
    active_index: 0,
  }), { flag: 'wx' });
  report.loopback_seed = seedUrl;
}

function launchProbe() {
  probe = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', helper,
    '-Directory', probeDirectory, '-TimeoutSeconds', '600'], {
    env: process.env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'], cwd: root,
  });
  probeClosed = once(probe, 'close');
  probe.stdout.resume();
  probe.stderr.on('data', (chunk) => { probeStderr = (probeStderr + chunk.toString()).slice(-32_000); });
  return registerResourceProcess(probe.pid).then((release) => { releaseProbe = release; });
}

async function launchApplication() {
  application = spawn(executable, [], { env: process.env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'], cwd: root });
  if (!application.pid) throw new Error('The Desktop process did not receive a PID.');
  applicationPid = application.pid;
  applicationClosed = once(application, 'exit');
  application.stdout.resume();
  application.stderr.on('data', (chunk) => { appStderr = (appStderr + chunk.toString()).slice(-32_000); });
  releaseApplication = await registerResourceProcess(applicationPid);
  await probeCommand('root', { pid: applicationPid });
  const snapshot = await probeCommand('snapshot');
  latestSnapshot = snapshot;
  check('probe verified the Desktop root executable and process identity',
    snapshot.processes.some((entry) => entry.pid === applicationPid && entry.alive
      && path.resolve(entry.executable).toLowerCase() === executable.toLowerCase()),
    snapshot.processes.find((entry) => entry.pid === applicationPid));
  report.desktop_pid = applicationPid;
}

function visibleTopLevelChrome(snapshot) {
  return (snapshot.windows || []).filter((window) => window.class_name === 'Chrome_WidgetWin_1'
    && window.visible && !window.child && (window.parent === 0 || window.root === window.hwnd));
}

function checkSafetyLimits(snapshot, phase) {
  const alive = (snapshot.processes || []).filter((entry) => entry.alive);
  const topLevel = visibleTopLevelChrome(snapshot);
  maxProcessCount = Math.max(maxProcessCount, alive.length);
  maxVisibleTopLevelWindows = Math.max(maxVisibleTopLevelWindows, topLevel.length);
  const record = {
    at: new Date().toISOString(), phase,
    alive_process_count: alive.length,
    visible_top_level_chrome_window_count: topLevel.length,
    visible_top_level_chrome_windows: topLevel,
  };
  report.samples[phase].push(record);
  if (alive.length > 32) throw new SafetyLimitError('More than 32 fixture processes; stopping the smoke early.', record);
  if (topLevel.length > 4) throw new SafetyLimitError('More than four visible top-level Chrome windows; stopping the smoke early.', record);
  return { processCount: alive.length, topLevelCount: topLevel.length, topLevel };
}

function probeTicksMatch(processEntry, metadata) {
  if (!Number.isFinite(Number(processEntry.started_ticks))) return false;
  const processTicks = BigInt(Math.trunc(Number(processEntry.started_ticks)));
  const epochTicks = 621_355_968_000_000_000n;
  const cimTicks = BigInt(new Date(metadata.created_utc).getTime()) * 10_000n + epochTicks;
  const difference = processTicks > cimTicks ? processTicks - cimTicks : cimTicks - processTicks;
  return difference <= 100_000n; // Win32 probe ticks and CIM CreationDate agree within 10 ms.
}

function extractConfigPath(commandLine) {
  const match = /"?--track-browser-config=([^\"]*?\.json)"?(?=\s|$)/i.exec(commandLine || '');
  return match?.[1]?.trim();
}

function readProcessMetadata(pid) {
  const script = `$ErrorActionPreference='Stop'; $p=Get-CimInstance Win32_Process -Filter "ProcessId = ${pid}"; if($null -eq $p){exit 4}; [pscustomobject]@{pid=[int]$p.ProcessId;parent_pid=[int]$p.ParentProcessId;created_utc=$p.CreationDate.ToUniversalTime().ToString('o');executable=$p.ExecutablePath;command_line=$p.CommandLine} | ConvertTo-Json -Compress`;
  const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Command', script], {
    env: process.env, cwd: root, windowsHide: true, encoding: 'utf8', timeout: 5_000,
  });
  if (result.error || result.status !== 0) return undefined;
  try { return JSON.parse(result.stdout.trim()); } catch { return undefined; }
}

async function inspectHyperframesHelper(processEntry, expectedProfile = cefProfile, expectedPort = expectedProjectPort) {
  if (!processEntry?.alive || processEntry.parent_pid !== applicationPid
      || path.basename(processEntry.executable || '').toLowerCase() !== 'track-content-browser.exe') return undefined;
  const cacheKey = `${processEntry.pid}:${expectedProfile}`;
  const cached = helperMetadataCache.get(cacheKey);
  if (cached && String(cached.started_ticks) === String(processEntry.started_ticks)) return cached.identity || undefined;
  const rememberOtherSurface = () => {
    helperMetadataCache.set(cacheKey, { started_ticks: processEntry.started_ticks, identity: null });
    return undefined;
  };
  const metadata = readProcessMetadata(processEntry.pid);
  if (!metadata || !metadata.executable || metadata.pid !== processEntry.pid || metadata.parent_pid !== applicationPid
      || path.basename(metadata.executable || '').toLowerCase() !== 'track-content-browser.exe'
      || path.resolve(metadata.executable).toLowerCase() !== path.resolve(processEntry.executable).toLowerCase()
      || !probeTicksMatch(processEntry, metadata)) return undefined;
  const configArgument = extractConfigPath(metadata.command_line);
  if (!configArgument) return undefined;
  if (path.dirname(path.resolve(configArgument)).toLowerCase() !== path.resolve(expectedProfile).toLowerCase()) return rememberOtherSurface();
  let config;
  try { config = JSON.parse(await readFile(configArgument, 'utf8')); } catch { return undefined; }
  if (path.resolve(config.profile || '').toLowerCase() !== path.resolve(expectedProfile).toLowerCase()
      || config.parent_process_id !== applicationPid || config.hide_chrome !== true
      || config.surface_policy == null) return undefined;
  let configUrl;
  try { configUrl = new URL(config.url); } catch { return undefined; }
  if (!['localhost', '127.0.0.1'].includes(configUrl.hostname) || Number(configUrl.port) !== expectedPort) return undefined;
  const identity = {
    pid: processEntry.pid,
    parent_pid: metadata.parent_pid,
    started_ticks: processEntry.started_ticks,
    created_utc: metadata.created_utc,
    executable: metadata.executable,
    config_path: path.resolve(configArgument),
    profile: path.resolve(config.profile),
    url: config.url,
    hide_chrome: config.hide_chrome,
  };
  helperMetadataCache.set(cacheKey, { started_ticks: processEntry.started_ticks, identity });
  report.process_identities.push(identity);
  return identity;
}

async function findHyperframesHelpers(snapshot, expectedProfile = cefProfile, expectedPort = expectedProjectPort) {
  const candidates = (snapshot.processes || []).filter((entry) => entry.alive
    && entry.parent_pid === applicationPid
    && path.basename(entry.executable || '').toLowerCase() === 'track-content-browser.exe');
  const matches = [];
  for (const entry of candidates) {
    const identity = await inspectHyperframesHelper(entry, expectedProfile, expectedPort);
    if (identity) matches.push(identity);
  }
  return matches;
}

async function attemptLogSummary(copyLines = true) {
  let entries = [];
  try { entries = await readdir(attemptsDirectory, { withFileTypes: true }); }
  catch (error) { if (error.code !== 'ENOENT') throw error; }
  const directories = entries.filter((entry) => entry.isDirectory()).map((entry) => entry.name).sort();
  let totalWarnings = 0;
  const copied = [];
  if (copyLines) {
    const destination = path.join(output, 'hyperframes-no-client-lines.ndjson');
    for (const attempt of directories) {
      const logPath = path.join(attemptsDirectory, attempt, 'cef.log');
      let info;
      try { info = await stat(logPath); } catch (error) { if (error.code === 'ENOENT') continue; throw error; }
      if (info.size > 16 * 1024 * 1024) { copied.push({ attempt, skipped: 'cef.log exceeds 16 MiB', bytes: info.size }); continue; }
      const text = await readFile(logPath, 'utf8');
      const matches = text.split(/\r?\n/).filter((line) => line.includes('Creating a chrome browser without a client'));
      totalWarnings += matches.length;
      if (matches.length) {
        const payload = matches.map((line) => JSON.stringify({ attempt, line })).join('\n') + '\n';
        await appendFile(destination, payload, 'utf8');
        copied.push({ attempt, warning_lines: matches.length, bytes: Buffer.byteLength(payload) });
      }
    }
  }
  return { attempt_count: directories.length, attempt_ids: directories, no_client_warning_count: totalWarnings, copied_log_lines: copied };
}

async function sample(phase, includeRuntime = false) {
  const snapshot = await probeCommand('snapshot');
  latestSnapshot = snapshot;
  const metrics = checkSafetyLimits(snapshot, phase);
  const sampleRecord = report.samples[phase].at(-1);
  sampleRecord.alive_processes = (snapshot.processes || []).filter((entry) => entry.alive);
  const helpers = await findHyperframesHelpers(snapshot);
  sampleRecord.hyperframes_helper_pids = helpers.map((entry) => entry.pid);
  sampleRecord.hyperframes_helper_count = helpers.length;
  if (includeRuntime && helpers.length > 0) {
    try {
      const status = await native(executable, ['browser', 'cdp']);
      const surface = status.surfaces?.find((entry) => entry.id === 'hyperframes_studio');
      sampleRecord.hyperframes_cdp_status = surface;
      sampleRecord.hyperframes_cdp_available = surface?.connection_status === 'available' && Boolean(surface.endpoint);
      if (sampleRecord.hyperframes_cdp_available) {
        const inventory = await targets(executable, 'hyperframes_studio');
        sampleRecord.hyperframes_targets = inventory.targets;
      }
    } catch (error) { sampleRecord.hyperframes_cdp_error = error.message; }
  }
  sampleRecord.attempt_count = (await attemptLogSummary(false)).attempt_count;
  const line = JSON.stringify(sampleRecord) + '\n';
  await appendFile(path.join(output, 'process-window-samples.ndjson'), line, 'utf8');
  return { snapshot, metrics, helpers, sampleRecord };
}

async function waitForHyperframesRuntime() {
  let candidatePid;
  let candidateSince = 0;
  return until('verified HyperFrames helper identity, plus CDP page when available', async () => {
    const observation = await sample('startup', true);
    const status = observation.sampleRecord.hyperframes_cdp_status;
    const helperIdentity = observation.helpers[0];
    if (!helperIdentity) { candidatePid = undefined; candidateSince = 0; return undefined; }
    if (candidatePid !== helperIdentity.pid) { candidatePid = helperIdentity.pid; candidateSince = Date.now(); }
    let projectPage;
    if (status?.connection_status === 'available' && status.endpoint) {
      try {
        const inventory = await targets(executable, 'hyperframes_studio');
        projectPage = inventory.targets.find((target) => {
          try {
            const url = new URL(target.url);
            return ['localhost', '127.0.0.1'].includes(url.hostname) && Number(url.port) === expectedProjectPort;
          } catch { return false; }
        });
      } catch (error) { observation.sampleRecord.hyperframes_cdp_target_error = error.message; }
    }
    // A verified helper profile and direct Desktop parent identify this
    // surface even when its CDP endpoint never comes up during a startup fault.
    if (!projectPage && Date.now() - candidateSince < 1_000) return undefined;
    runtimeEndpointBeforeFailure = status?.endpoint || null;
    report.hyperframes_runtime = {
      readiness: projectPage ? 'verified-cdp-target-and-helper' : 'verified-helper-profile-and-parent; cdp-unavailable',
      endpoint: runtimeEndpointBeforeFailure,
      target: projectPage || null,
      helper: helperIdentity,
      concurrent_hyperframes_helpers: observation.helpers,
    };
    return observation;
  }, 90_000);
}

function terminateExactProcessScript(identity) {
  if (![cefProfile, path.join(data, 'tools-cef-profile')].some((allowed) => path.resolve(allowed) === path.resolve(identity.profile))) {
    throw new Error('Fault injection is restricted to the two synthetic local CEF profiles.');
  }
  const pid = Number(identity.pid);
  const parent = Number(identity.parent_pid);
  const configPath = path.resolve(identity.config_path);
  const executablePath = path.resolve(identity.executable);
  const csharp = String.raw`
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class BrowserStormExactTerminator {
  [StructLayout(LayoutKind.Sequential)] struct FILETIME { public uint low, high; }
  [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
  [DllImport("kernel32.dll", SetLastError=true)] static extern bool GetProcessTimes(IntPtr process, out FILETIME created, out FILETIME exited, out FILETIME kernel, out FILETIME user);
  [DllImport("kernel32.dll", EntryPoint="QueryFullProcessImageNameW", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)] static extern bool QueryFullProcessImageName(IntPtr process, uint flags, StringBuilder path, ref uint size);
  [DllImport("kernel32.dll", SetLastError=true)] static extern bool TerminateProcess(IntPtr process, uint exitCode);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
  public static void Terminate(int pid, string expectedImage, long expectedCreationFileTime) {
    const uint PROCESS_TERMINATE=0x0001, PROCESS_QUERY_LIMITED_INFORMATION=0x1000, SYNCHRONIZE=0x00100000;
    IntPtr handle=OpenProcess(PROCESS_TERMINATE|PROCESS_QUERY_LIMITED_INFORMATION|SYNCHRONIZE,false,(uint)pid);
    if(handle==IntPtr.Zero)throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(),"OpenProcess exact CEF helper failed.");
    try {
      FILETIME created,exited,kernel,user;
      if(!GetProcessTimes(handle,out created,out exited,out kernel,out user))throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(),"GetProcessTimes exact CEF helper failed.");
      long actualCreation=((long)created.high<<32)|created.low;
      // CIM CreationDate has microsecond precision; GetProcessTimes has 100 ns.
      if(Math.Abs(actualCreation-expectedCreationFileTime)>10)throw new InvalidOperationException("CEF helper PID creation time changed before fault injection: "+actualCreation+" / "+expectedCreationFileTime);
      StringBuilder image=new StringBuilder(32768); uint size=(uint)image.Capacity;
      if(!QueryFullProcessImageName(handle,0,image,ref size)||!String.Equals(image.ToString(),expectedImage,StringComparison.OrdinalIgnoreCase))throw new InvalidOperationException("CEF helper image changed before fault injection.");
      if(!TerminateProcess(handle,2))throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(),"TerminateProcess exact CEF helper failed.");
    } finally { CloseHandle(handle); }
  }
}`;
  return `$ErrorActionPreference='Stop'; $expectedPid=${pid}; $expectedParent=${parent}; $expectedConfig=${psQuote(configPath)}; $expectedExe=${psQuote(executablePath)}; $p=Get-CimInstance Win32_Process -Filter "ProcessId = $expectedPid"; if($null -eq $p){throw 'Verified CEF helper no longer exists.'}; if([int]$p.ParentProcessId -ne $expectedParent){throw 'CEF helper parent PID changed.'}; if([IO.Path]::GetFullPath($p.ExecutablePath) -ine $expectedExe){throw 'CEF helper executable changed.'}; if(([string]$p.CommandLine).IndexOf($expectedConfig,[StringComparison]::OrdinalIgnoreCase) -lt 0){throw 'CEF helper config path changed.'}; $config=Get-Content -LiteralPath $expectedConfig -Raw | ConvertFrom-Json; if([IO.Path]::GetFullPath($config.profile) -ine ${psQuote(identity.profile)} -or [int]$config.parent_process_id -ne $expectedParent -or $config.hide_chrome -ne $true){throw 'CEF helper config identity changed.'}; Add-Type -TypeDefinition ${psQuote(csharp)}; [BrowserStormExactTerminator]::Terminate($expectedPid,$expectedExe,[long]$p.CreationDate.ToFileTimeUtc()); Write-Output ('TERMINATED_VERIFIED_PID=' + $expectedPid)`;
}

function terminateVerifiedHelper(identity) {
  const script = terminateExactProcessScript(identity);
  const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-Command', script], {
    env: process.env, cwd: root, windowsHide: true, encoding: 'utf8', timeout: 10_000,
  });
  if (result.error || result.status !== 0 || !result.stdout.includes(`TERMINATED_VERIFIED_PID=${identity.pid}`)) {
    throw new Error(`Fault injection refused or failed for the verified HyperFrames helper PID ${identity.pid}: ${result.stderr || result.error?.message || result.status}`);
  }
  return { stdout: result.stdout.trim(), stderr: result.stderr.trim(), status: result.status };
}

async function observeAfterFailure() {
  const end = Date.now() + 15_000;
  while (Date.now() < end) {
    const observation = await sample('after_failure', true);
    const attempts = await attemptLogSummary(false);
    postCrashAttemptCount = attempts.attempt_count;
    for (const identity of observation.helpers) if (!preFailureHelperPids.has(identity.pid)) postCrashHelperPids.add(identity.pid);
    if (observation.sampleRecord.hyperframes_cdp_available) postCrashCdpAvailable = true;
    observation.sampleRecord.attempt_count = attempts.attempt_count;
    await delay(250);
  }
}

async function copyNoClientLogEvidence() {
  report.hyperframes_attempt_logs = await attemptLogSummary(true);
}

async function closeFixture() {
  if (application && application.exitCode === null && probe && probe.exitCode === null) {
    try { await probeCommand('close', {}, 8_000); report.normal_close_requested = true; }
    catch (error) { report.normal_close_error = error.message; }
    const result = await Promise.race([applicationClosed, delay(30_000).then(() => undefined)]);
    report.normal_close_result = Array.isArray(result) ? { exit_code: result[0], signal: result[1] } : null;
  }
  if (probe && probe.exitCode === null) {
    let cleanupVerified = false;
    try {
      // Chromium children may finish just after Desktop. Give the owned tree
      // time to drain before deciding that forced cleanup was necessary.
      const drainDeadline = Date.now() + 8_000;
      while (Date.now() < drainDeadline) {
        const draining = await probeCommand('snapshot', {}, 4_000);
        if (draining.processes.every((entry) => !entry.alive)) break;
        await delay(200);
      }
      const before = await probeCommand('snapshot', {}, 8_000);
      report.processes_before_fixture_cleanup = before.processes;
      const cleanup = await probeCommand('cleanup', {}, 15_000);
      report.fixture_cleanup = cleanup;
      const after = await until('verified fixture process tree cleanup', async () => {
        const snapshot = await probeCommand('snapshot', {}, 8_000);
        report.processes_after_fixture_cleanup = snapshot.processes;
        return snapshot.processes.every((entry) => !entry.alive) ? snapshot : undefined;
      }, 8_000, true);
      cleanupVerified = after.processes.every((entry) => !entry.alive);
    } catch (error) { report.fixture_cleanup_error = error.message; }
    report.fixture_cleanup_verified = cleanupVerified;
    try { await probeCommand('stop', {}, 8_000); } catch (error) { report.probe_stop_error = error.message; }
    await Promise.race([probeClosed, delay(3_000)]).catch(() => undefined);
    report.probe_stopped = probe.exitCode !== null;
  }
  await copyNoClientLogEvidence().catch((error) => { report.attempt_log_copy_error = error.message; });
  if (report.desktop_pid && report.probe_stopped) {
    try {
      const identities = [...(report.processes_before_fixture_cleanup || []), ...(report.processes_after_fixture_cleanup || [])];
      report.window_event_evidence = await inspectProbeEvidence(probeDirectory, applicationPid, identities);
    } catch (error) { report.window_evidence_error = error.message; }
  }
  if (!application && !probe) report.fixture_cleanup_verified = true;
  if (server) await new Promise((resolve) => server.close(resolve));
  if (releaseApplication) { await releaseApplication().catch(() => undefined); releaseApplication = undefined; }
  if (releaseProbe) { await releaseProbe().catch(() => undefined); releaseProbe = undefined; }
  report.app_stderr = appStderr;
  report.probe_stderr = probeStderr;
  const resolvedProfile = path.resolve(profile);
  const fixturePrefix = path.resolve(fixtureRoot) + path.sep;
  if (report.fixture_cleanup_verified && resolvedProfile.toLowerCase().startsWith(fixturePrefix.toLowerCase())) {
    try {
      await rm(resolvedProfile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
      report.synthetic_profile_removed = true;
    } catch (error) {
      report.synthetic_profile_removed = false;
      report.profile_removal_error = error.message;
    }
  } else if (resolvedProfile.toLowerCase().startsWith(fixturePrefix.toLowerCase())) {
    report.synthetic_profile_removed = false;
  }
}

async function runSmoke() {
  await mkdir(profile);
  await mkdir(probeDirectory);
  Object.assign(process.env, resourceLeaseEnvironment(), {
    TRACK_CONTENT_DESKTOP_DATA_DIR: data,
    TRACK_CONTENT_PROJECT_ROOT: path.join(root, 'project'),
    TRACK_GUI_PROJECT_STATE: 'empty',
    TRACK_GUI_INITIAL_SCREEN: 'home',
    TRACK_GUI_INITIAL_PANEL: 'agents',
  });

  await initializeSyntheticRegistryRoot();
  await resolveCanonicalProject();
  await startLoopbackSeed();

  await launchProbe();
  await until('Win32 probe startup', async () => {
    try { await access(path.join(probeDirectory, 'ready.json')); return true; }
    catch (error) { if (error.code === 'ENOENT') return undefined; throw error; }
  }, 10_000);
  await launchApplication();
  const session = await until('live Home/Agents Desktop session', async () => {
    const status = await native(executable, ['desktop', 'status']);
    const owned = status.sessions?.find((entry) => (entry.process_id ?? entry.pid) === applicationPid);
    return owned ? await selectSession(executable, owned.session_id) : undefined;
  }, 30_000);
  sessionId = session.session_id;
  check('Desktop opened at Home with the Agents panel', session.state.screen === 'home' && session.state.panel?.tab === 'agents', {
    screen: session.state.screen, panel: session.state.panel,
  });

  await run({ action: 'select_project', project_id: project.project_id });
  await until('canonical project activation', async () => {
    const current = await state();
    return current.project_id === project.project_id ? current : undefined;
  }, 15_000);
  const active = await state();
  check('canonical project is active while Desktop remains on Home/Agents', active.project_id === project.project_id
    && active.screen === 'home' && active.panel?.tab === 'agents', {
      project_id: active.project_id, screen: active.screen, panel: active.panel,
    });

  const ready = await waitForHyperframesRuntime();
  const route = [
    { destination: 'browser', screen: 'browser', surface: 'navigator', label: 'Navigateur' },
    { destination: 'hyperframes-studio', screen: 'browser', surface: 'hyperframes-studio', label: 'HyperFrames' },
    { destination: 'home', screen: 'home', label: 'Accueil' },
  ];
  report.workspace_route = [];
  for (const step of route) {
    await run({ action: 'navigate', destination: step.destination });
    const current = await until(`${step.label} workspace`, async () => {
      const value = await state();
      report.last_route_state = { screen: value.screen, browser_surface: value.browser_surface,
        pending_screen: value.pending_screen, pending_browser_surface: value.pending_browser_surface,
        browser_workspaces: value.browser_workspaces };
      return value.screen === step.screen && (!step.surface || value.browser_surface === step.surface) ? value : undefined;
    }, 15_000);
    report.workspace_route.push({ destination: step.label, screen: current.screen, browser_surface: current.browser_surface || null });
    const observation = await sample('startup', true);
    report.workspace_route.at(-1).helper_pids = observation.helpers.map((identity) => identity.pid);
    report.workspace_route.at(-1).attempt_count = observation.sampleRecord.attempt_count;
  }

  baselineAttemptCount = (await attemptLogSummary(false)).attempt_count;
  report.before_failure = {
    observed_at: new Date().toISOString(),
    process_count: ready.metrics.processCount,
    visible_top_level_chrome_windows: ready.metrics.topLevel,
    hyperframes_helper: ready.helpers[0],
    attempt_count: baselineAttemptCount,
  };

  const beforeFailureEnd = Date.now() + 5_000;
  while (Date.now() < beforeFailureEnd) {
    await sample('before_failure', true);
    await delay(250);
  }
  const stableSnapshot = latestSnapshot;
  const stableHelpers = await findHyperframesHelpers(stableSnapshot);
  behaviorCheck('exactly one HyperFrames helper is live before fault injection', stableHelpers.length === 1, stableHelpers);
  check('at least one profile-verified HyperFrames helper is live for the single fault injection', stableHelpers.length > 0, stableHelpers);
  preFailureHelperCount = stableHelpers.length;
  preFailureHelperPids = new Set(stableHelpers.map((identity) => identity.pid));
  runtimeHelper = stableHelpers[0];
  const afterWaitAttempts = await attemptLogSummary(false);
  report.before_failure.attempt_count_after_observation = afterWaitAttempts.attempt_count;
  behaviorCheck('steady preparation does not repeatedly start the HyperFrames helper',
    afterWaitAttempts.attempt_count === baselineAttemptCount,
    { initial: baselineAttemptCount, after_observation: afterWaitAttempts.attempt_count });
  runtimeEndpointBeforeFailure = report.hyperframes_runtime.endpoint;
  // The synthetic profile has no authenticated Tools editing session. Fault
  // that component as well: qualify its failure latch, then close normally
  // without substituting a fake "saved" acknowledgement for the web shell.
  const toolsProfile = path.join(data, 'tools-cef-profile');
  const toolsHelpers = await findHyperframesHelpers(latestSnapshot, toolsProfile, 3100);
  check('exactly one verified Tools helper is ready for fault injection', toolsHelpers.length === 1);
  const toolsAttempts = path.join(toolsProfile, 'attempt-logs');
  const toolsAttemptsBefore = (await readdir(toolsAttempts)).length;
  report.tools_fault_injection = { helper: toolsHelpers[0], attempts_before: toolsAttemptsBefore,
    result: terminateVerifiedHelper(toolsHelpers[0]), observed_at: new Date().toISOString() };

  const fault = terminateVerifiedHelper(runtimeHelper);
  report.fault_injection = {
    action: 'TerminateProcess on one exact helper PID after rechecking profile config, direct parent PID, executable and process creation time.',
    helper: runtimeHelper,
    result: fault,
    observed_at: new Date().toISOString(),
  };

  await observeAfterFailure();
  const finalAttempts = await attemptLogSummary(false);
  postCrashAttemptCount = finalAttempts.attempt_count;
  const retryDetails = {
    attempts_before_failure: afterWaitAttempts.attempt_count,
    attempts_after_failure: postCrashAttemptCount,
    new_attempt_count: Math.max(0, postCrashAttemptCount - afterWaitAttempts.attempt_count),
    new_helper_pids: [...postCrashHelperPids],
    hyperframes_cdp_became_available: postCrashCdpAvailable,
    previous_endpoint: runtimeEndpointBeforeFailure,
    max_fixture_process_count: maxProcessCount,
    max_visible_top_level_chrome_windows: maxVisibleTopLevelWindows,
  };
  report.after_failure = retryDetails;
  const toolsAttemptsAfter = (await readdir(toolsAttempts)).length;
  const remainingTools = await findHyperframesHelpers(latestSnapshot, toolsProfile, 3100);
  report.tools_after_failure = { attempts_after: toolsAttemptsAfter, helper_pids: remainingTools.map((entry) => entry.pid) };
  behaviorCheck('the Tools helper also remains stopped after its fault', toolsAttemptsAfter === toolsAttemptsBefore && remainingTools.length === 0,
    report.tools_after_failure);
  behaviorCheck('no visible top-level Chrome windows appeared during bounded observation', maxVisibleTopLevelWindows === 0, {
    maximum: maxVisibleTopLevelWindows,
    samples: [...report.samples.startup, ...report.samples.before_failure, ...report.samples.after_failure]
      .filter((entry) => entry.visible_top_level_chrome_window_count > 0),
  });
  behaviorCheck('the helper fault does not trigger an automatic HyperFrames restart',
    retryDetails.new_attempt_count === 0 && retryDetails.new_helper_pids.length === 0
      && (preFailureHelperCount !== 1 || !retryDetails.hyperframes_cdp_became_available),
    retryDetails);
  check('fixture stayed below the 32-process hard safety cap', maxProcessCount <= 32, maxProcessCount);
  check('fixture stayed below the four-visible-top-level-window hard safety cap', maxVisibleTopLevelWindows <= 4, maxVisibleTopLevelWindows);
}

try {
  await withResourceLease({
    profile: 'native-browser-window-storm-smoke',
    memoryMiB: 2048,
    cpuThreads: 2,
    locks: ['native:cef-window-check', 'native-gui-diagnostic', 'project-registry-write', 'project-write:desktop-global'],
  }, async () => {
    try { await runSmoke(); }
    catch (error) { report.scenario_error = error.stack; throw error; }
    finally {
      try { await closeFixture(); }
      finally {
        for (const key of Object.keys(process.env)) if (!Object.hasOwn(savedEnvironment, key)) delete process.env[key];
        Object.assign(process.env, savedEnvironment);
      }
    }
  }, { waitTimeoutMs: 30_000, onWaiting: () => process.stdout.write('Waiting for native CEF/window diagnostic leases…\n') });
} catch (error) {
  if (error instanceof SafetyLimitError) {
    safetyAbort = { message: error.message, detail: error.detail, observed_at: new Date().toISOString() };
    report.safety_abort = safetyAbort;
    if (!baseline) failure = error;
  } else {
    failure = error;
    report.error = error.stack;
  }
}

if (report.desktop_pid) {
  report.normal_close_succeeded = report.normal_close_result?.exit_code === 0;
  if (!report.normal_close_succeeded) failure ||= new Error(`Desktop normal close failed: ${JSON.stringify(report.normal_close_result)}.`);
}
const forcedFixturePids = report.fixture_cleanup?.killed_pids || [];
if (report.desktop_pid && report.fixture_cleanup) {
  const entry = { name: 'normal close leaves no verified fixture process requiring forced cleanup', passed: forcedFixturePids.length === 0,
    observed_at: new Date().toISOString(), detail: forcedFixturePids };
  report.checks.push(entry);
  if (!entry.passed) {
    report.defects.push(entry);
    if (!baseline) failure ||= new Error(`${entry.name}: ${JSON.stringify(forcedFixturePids)}`);
  }
}
if (report.desktop_pid && !report.fixture_cleanup_verified) failure ||= new Error('Fixture process cleanup could not be verified; synthetic profile was preserved.');
if (report.hyperframes_attempt_logs) {
  const count = report.hyperframes_attempt_logs.no_client_warning_count;
  const entry = { name: 'every Chrome-created browser has a CEF client', passed: count === 0,
    observed_at: new Date().toISOString(), detail: { no_client_warnings: count } };
  report.checks.push(entry);
  if (!entry.passed) {
    report.defects.push(entry);
    if (!baseline) failure ||= new Error(`${entry.name}: ${count} warnings.`);
  }
}
if (report.desktop_pid) {
  if (report.attempt_log_copy_error || !report.hyperframes_attempt_logs
      || report.hyperframes_attempt_logs.copied_log_lines.some((entry) => entry.skipped)) {
    failure ||= new Error('CEF log evidence is missing, unreadable or incomplete.');
  }
  if (!report.window_event_evidence || report.window_evidence_error) {
    failure ||= new Error('WinEvent evidence could not be verified.');
  } else {
    const evidence = report.window_event_evidence;
    const entry = { name: 'no autonomous fixture Chrome window in WinEvents', passed: evidence.escaped_events === 0,
      detail: { escaped_events: evidence.escaped_events, escaped_windows: evidence.escaped_windows } };
    report.checks.push(entry);
    if (!entry.passed) { report.defects.push(entry); if (!baseline) failure ||= new Error(entry.name); }
    if (evidence.callback_errors.length) failure ||= new Error('WinEvent callback errors prevent a complete observation.');
  }
}

report.completed_at = new Date().toISOString();
report.max_fixture_process_count = maxProcessCount;
report.max_visible_top_level_chrome_windows = maxVisibleTopLevelWindows;
report.status = safetyAbort ? 'baseline-inconclusive-safety-limit' : failure ? 'failed' : baseline ? 'baseline-recorded' : 'passed';
report.passed = baseline ? (failure ? false : null) : !failure;
await writeFile(path.join(output, 'report.json'), JSON.stringify(report, null, 2), { flag: 'wx' });
process.stdout.write(`${JSON.stringify({ ok: !failure, status: report.status, checks: report.checks.length,
  defects: report.defects.length, report: path.join(output, 'report.json') })}\n`);
if (failure) process.stderr.write(`${failure.stack}\n`);
// Native children can inherit a stdio pipe even after their verified exit.
// Cleanup was already checked above; do not leave this diagnostic Node alive.
process.exit(failure ? 1 : 0);
