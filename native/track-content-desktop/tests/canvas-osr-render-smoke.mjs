// Real CEF OSR render smoke. The Desktop data profile and synthetic media are
// disposable; canonical project files are read only.
// Usage: node tests/canvas-osr-render-smoke.mjs <absolute-exe> <new-work-dir>
import { spawn, spawnSync } from 'node:child_process';
import { createHash, randomBytes, randomUUID } from 'node:crypto';
import { createServer } from 'node:http';
import { once } from 'node:events';
import { DatabaseSync } from 'node:sqlite';
import { createReadStream } from 'node:fs';
import { access, appendFile, copyFile, cp, mkdir, readFile, readdir, realpath, rename, rm, stat as statFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { findExecutable, native, selectSession, submit } from '../agent-control/core.mjs';
import { connectPage, targets } from '../agent-control/cdp.mjs';
import { desktopCanvasContext, openDesktopCanvasPage } from '../../../tools/canvas-desktop-browser.mjs';
import { projectServicesReady } from '../../../tools/project-services.mjs';
import { grantCefRuntimeSandboxReadAccess } from '../packaging/cef-runtime-sandbox-acl.mjs';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const savedEnvironment = { ...process.env };
const schedulerDirectory = path.join(root, 'work', 'resource-scheduler');
process.env.TRACK_RESOURCE_SCHEDULER_DIR = schedulerDirectory;
const { registerResourceProcess, resourceLeaseEnvironment, withResourceLease } = await import('../../../tools/resource-scheduler.mjs');
const helper = fileURLToPath(new URL('./helpers/browser-window-probe.ps1', import.meta.url));
const positional = process.argv.slice(2);
const resumeStagedApp = positional[2] === '--resume-staged-app';
if (process.platform !== 'win32') throw new Error('Ce smoke test exige Windows et le runtime CEF réel.');
if (positional.length !== (resumeStagedApp ? 3 : 2) || positional.slice(0, 2).some((value) => !path.isAbsolute(value))) {
  throw new Error('Usage: node tests/canvas-osr-render-smoke.mjs <exe-source-absolu> <nouveau-dossier-sous-work> [--resume-staged-app]');
}

const sourceExecutable = path.resolve(await findExecutable(positional[0]));
const output = path.resolve(positional[1]);
const workRoot = path.join(root, 'work');
const outputRelative = path.relative(workRoot, output);
if (!outputRelative || outputRelative === '..' || outputRelative.startsWith(`..${path.sep}`) || path.isAbsolute(outputRelative)) {
  throw new Error('Le dossier de résultat doit être un nouveau dossier sous work/.');
}
if (path.basename(sourceExecutable).toLowerCase() !== 'track-content-desktop.exe') {
  throw new Error('L’exécutable doit être track-content-desktop.exe.');
}
if (resumeStagedApp) {
  const existingOutput = await statFile(output);
  if (!existingOutput.isDirectory()) throw new Error('Le dossier de reprise doit déjà exister.');
  try {
    const previousReportPath = path.join(output, 'report.json');
    const previousReport = JSON.parse(await readFile(previousReportPath, 'utf8'));
    if (!['running', 'failed'].includes(previousReport.status)) {
      throw new Error(`Refus de reprendre un smoke avec un rapport terminal ${previousReport.status}.`);
    }
    const archivePath = path.join(output, `report.incomplete-${Date.now()}-${randomUUID().slice(0, 8)}.json`);
    await rename(previousReportPath, archivePath);
  } catch (error) { if (error.code !== 'ENOENT') throw error; }
} else {
  await mkdir(output); // Refuse to overwrite previous evidence.
}
const resolvedWorkRoot = await realpath(workRoot);
const resolvedOutputDirectory = await realpath(output);
const canonicalOutputRelative = path.relative(resolvedWorkRoot, resolvedOutputDirectory);
if (!canonicalOutputRelative || canonicalOutputRelative === '..' || canonicalOutputRelative.startsWith(`..${path.sep}`) || path.isAbsolute(canonicalOutputRelative)) {
  throw new Error(`Le dossier de smoke résolu sort du work canonique : ${resolvedOutputDirectory}`);
}

// CEF's LPAC ACL is tested only on this throwaway copy under work/<run>/app.
// Never apply it to the source bundle, repository runtime, or installed app.
const stagedAppDirectory = path.join(output, 'app');
const executable = path.join(stagedAppDirectory, 'track-content-desktop.exe');
const sourceRuntimeDirectory = path.join(path.dirname(sourceExecutable), 'runtime');
const developmentRuntimeDirectory = path.join(root, 'native', 'track-content-desktop', 'runtime');
const runtimeDirectory = path.join(stagedAppDirectory, 'runtime');
const cefRuntimeDirectory = path.join(runtimeDirectory, 'cef', '154.0.34');

const attemptSuffix = resumeStagedApp ? `resume-${Date.now()}-${randomUUID().slice(0, 8)}` : null;
const fixture = path.join(output, attemptSuffix ? `fixture-${attemptSuffix}` : 'fixture');
const userProfile = path.join(fixture, 'UserProfile');
const localAppData = path.join(fixture, 'LocalAppData');
const roamingAppData = path.join(fixture, 'RoamingAppData');
const temporaryDirectory = path.join(fixture, 'Temp');
const data = path.join(userProfile, '.track-content', 'TrackContent', 'Desktop');
const probeDirectory = path.join(output, attemptSuffix ? `probe-${attemptSuffix}` : 'probe');
const inputDirectory = path.join(output, attemptSuffix ? `input-${attemptSuffix}` : 'input');
const reportPath = path.join(output, 'report.json');
const ffmpeg = path.join(root, 'native', 'track-content-desktop', 'runtime', 'ffmpeg.exe');
const ffprobe = path.join(root, 'native', 'track-content-desktop', 'runtime', 'ffprobe.exe');
const report = {
  format: 'track-content-canvas-osr-render-smoke',
  schema_version: 1,
  started_at: new Date().toISOString(),
  source_executable: sourceExecutable,
  executable,
  staged_runtime_directory: runtimeDirectory,
  staged_cef_runtime_directory: cefRuntimeDirectory,
  output_directory: output,
  isolated_profile: true,
  isolated_user_profile: userProfile,
  isolated_desktop_data_dir: data,
  canonical_project_root: path.join(root, 'project'),
  canonical_project_files_read_only: true,
  render_mode_requested: 'cef_osr',
  render_debug_log: path.join(output, 'diagnostics', 'render-debug.ndjson'),
  proofs: {
    studio_osr: { status: 'pending' },
    generic_canvas_webcodecs: { status: 'pending' },
  },
  project: null,
  composition: null,
  checks: [],
  tools_targets_before: null,
  tools_targets_after: null,
};

const progressPath = path.join(output, 'diagnostics', 'runtime-stage-progress.ndjson');
let progressQueue = Promise.resolve();
let reportWriteQueue = Promise.resolve();
function persistReport() {
  reportWriteQueue = reportWriteQueue.catch(() => undefined).then(async () => {
    const temporaryPath = `${reportPath}.next`;
    await writeFile(temporaryPath, `${JSON.stringify(report, null, 2)}\n`, 'utf8');
    await rename(temporaryPath, reportPath);
  });
  return reportWriteQueue;
}
async function stageProgress(stage, detail = {}) {
  report.current_stage = stage;
  report.last_stage_detail = detail;
  await persistReport();
  const entry = { at: new Date().toISOString(), stage, ...detail };
  progressQueue = progressQueue.catch(() => undefined).then(async () => {
    await mkdir(path.dirname(progressPath), { recursive: true });
    await appendFile(progressPath, `${JSON.stringify(entry)}\n`, 'utf8');
  });
  await progressQueue;
  process.stdout.write(`[smoke] ${stage}${detail.path ? ` ${detail.path}` : ''}${detail.duration_ms !== undefined ? ` (${detail.duration_ms} ms)` : ''}\n`);
}

let app;
let appClosed;
let appRelease;
let appPid;
let appStderr = '';
let probe;
let probeClosed;
let probeRelease;
let probeStderr = '';
let sessionId;
let failure;
let cleanupReport = {};

// Preserve a running report and stage journal if a slow hash or external stop
// interrupts the process before the final report can be written.
report.status = 'running';
report.stage_progress = path.relative(output, progressPath);
await writeFile(reportPath, `${JSON.stringify(report, null, 2)}\n`, { flag: 'wx' });

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function closeSmokeHttpServer(server) {
  await new Promise((resolve, reject) => {
    let settled = false;
    const finish = (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(forceCloseTimer);
      clearTimeout(deadlineTimer);
      if (error) reject(error);
      else resolve();
    };
    const forceCloseTimer = setTimeout(() => server.closeAllConnections?.(), 2_000);
    const deadlineTimer = setTimeout(() => finish(new Error('Le serveur HTTP local du smoke ne s’est pas fermé dans les 10 secondes.')), 10_000);
    server.close(finish);
    server.closeIdleConnections?.();
  });
}
async function removeTreeWithRetry(target) {
  for (let attempt = 0; attempt < 12; attempt += 1) {
    try { await rm(target, { recursive: true, force: true }); return; }
    catch (error) {
      if (!['EBUSY', 'EPERM', 'ENOTEMPTY'].includes(error?.code) || attempt === 11) throw error;
      await delay(250 * (attempt + 1));
    }
  }
}
function check(name, passed, detail) {
  const entry = { name, passed: Boolean(passed), detail, at: new Date().toISOString() };
  report.checks.push(entry);
  void persistReport().catch((error) => { report.progress_write_error = error.message; });
  if (!entry.passed) throw new Error(`${name}: ${JSON.stringify(detail)}`);
}

async function until(description, action, timeoutMs) {
  const deadline = Date.now() + timeoutMs;
  let lastError;
  while (Date.now() < deadline) {
    try {
      const value = await action();
      if (value) return value;
    } catch (error) { lastError = error; }
    if (app && app.exitCode !== null) throw new Error(`Desktop fermé avant ${description}: ${app.exitCode}; ${appStderr}`);
    await delay(200);
  }
  throw new Error(`Délai dépassé pendant ${description}${lastError ? `: ${lastError.message}` : ''}.`);
}

async function probeCommand(action, extra = {}, timeoutMs = 12_000) {
  const id = randomUUID();
  const temporary = path.join(probeDirectory, `${id}.tmp`);
  await writeFile(temporary, JSON.stringify({ id, action, ...extra }), { flag: 'wx' });
  await rename(temporary, path.join(probeDirectory, `${id}.request.json`));
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const result = JSON.parse(await readFile(path.join(probeDirectory, `${id}.result.json`), 'utf8'));
      if (!result.ok) throw new Error(`Win32 ${action}: ${result.error}`);
      return result;
    } catch (error) {
      if (error.code !== 'ENOENT' && !(error instanceof SyntaxError)) throw error;
    }
    await delay(50);
  }
  throw new Error(`Le probe Win32 n’a pas répondu à ${action}.`);
}

async function sessionState() {
  const deadline = Date.now() + 5_000;
  while (true) {
    try { return (await selectSession(executable, sessionId)).state; }
    catch (error) {
      if (!/database is (?:locked|busy)/iu.test(error.message) || Date.now() >= deadline) throw error;
      await delay(100);
    }
  }
}

async function liveSessionEvidence() {
  const session = await selectSession(executable, sessionId);
  const heartbeatAgeMs = Date.now() - Number(session.updated_at_ms || 0);
  if (session.process_id !== appPid || heartbeatAgeMs < 0 || heartbeatAgeMs > 5_000) {
    throw new Error(`Session Desktop non suffisamment fraîche avant une commande : ${JSON.stringify({
      expected_process_id: appPid,
      process_id: session.process_id,
      heartbeat_age_ms: heartbeatAgeMs,
    })}`);
  }
  return { session_id: session.session_id, process_id: session.process_id, updated_at_ms: session.updated_at_ms, heartbeat_age_ms: heartbeatAgeMs };
}

async function waitForStableSessionHeartbeat() {
  let previousHeartbeat = null;
  return until('reprise et stabilisation du heartbeat Desktop après le démarrage CEF', async () => {
    let session;
    try { session = await selectSession(executable, sessionId); }
    catch { previousHeartbeat = null; return undefined; }
    const heartbeat = Number(session.updated_at_ms || 0);
    const age = Date.now() - heartbeat;
    if (session.process_id !== appPid || age < 0 || age > 5_000) {
      previousHeartbeat = null;
      return undefined;
    }
    const advanced = previousHeartbeat !== null && heartbeat > previousHeartbeat;
    previousHeartbeat = heartbeat;
    return advanced ? session : undefined;
  }, 120_000);
}

async function selectSmokeProject(projectId) {
  const command = { action: 'select_project', project_id: projectId };
  // Do not enqueue against a stale startup session. This check is deliberately
  // adjacent to submit() so failure stops here without leaving a ghost command.
  report.project_selection_session_preflight = await liveSessionEvidence();
  try {
    return await submit(executable, { command }, { sessionId, agentId: 'canvas-osr-smoke' });
  } catch (error) {
    const requestId = error?.receipt?.request_id;
    if (!requestId || !['queued', 'running'].includes(error.receipt.status)) throw error;

    // submit() deliberately stops when a session disappears with a command in
    // flight. Reconcile that exact request; never submit it a second time.
    const trace = {
      request_id: requestId,
      initial_receipt: error.receipt,
      observations: [],
      started_at: new Date().toISOString(),
    };
    report.project_selection_reconciliation = trace;
    const deadline = Date.now() + 30_000;
    let terminal;
    let lastObservationAt = 0;
    let lastState;
    while (Date.now() < deadline) {
      const receipt = await native(executable, ['desktop', 'result', requestId]);
      trace.latest_receipt = receipt;
      if (['completed', 'failed', 'cancelled'].includes(receipt.status)) {
        terminal = receipt;
        trace.terminal_receipt = receipt;
        break;
      }
      if (Date.now() - lastObservationAt >= 2_000) {
        lastObservationAt = Date.now();
        try {
          lastState = await sessionState();
          trace.observations.push({ at: new Date().toISOString(), receipt, session_state: lastState });
        } catch (stateError) {
          trace.observations.push({ at: new Date().toISOString(), receipt, session_state_error: stateError.message });
        }
      }
      await delay(500);
    }
    trace.finished_at = new Date().toISOString();
    if (!terminal) {
      try { trace.final_receipt = await native(executable, ['desktop', 'result', requestId]); }
      catch (receiptError) { trace.final_receipt_error = receiptError.message; }
      try { trace.final_session_state = await sessionState(); }
      catch (stateError) { trace.final_session_state_error = stateError.message; }
      try { trace.events = await native(executable, ['desktop', 'events', sessionId, '0', '0']); }
      catch (eventError) { trace.events_error = eventError.message; }
      throw new Error(`La commande select_project ${requestId} n’a pas de reçu terminal; aucune nouvelle commande n’a été envoyée. ${JSON.stringify(trace)}`);
    }
    const commandState = terminal.result?.value?.state;
    const reconciliation = {
      request_id: requestId,
      status: terminal.status,
      ok: terminal.result?.ok === true,
      disposition: terminal.result?.value?.disposition || null,
      project_id: commandState?.project_id || null,
      session_id: terminal.session_id || null,
    };
    report.project_selection_reconciliation = reconciliation;
    if (terminal.status !== 'completed'
      || terminal.result?.ok !== true
      || terminal.result?.value?.disposition !== 'applied'
      || commandState?.project_id !== projectId) {
      throw new Error(`La commande select_project ${requestId} n’a pas un reçu appliqué avec le projet attendu; aucune nouvelle commande n’a été envoyée. ${error.message}`);
    }

    const currentStatus = await native(executable, ['desktop', 'status']);
    const liveSession = currentStatus.sessions?.find((entry) => entry.session_id === sessionId);
    if (!liveSession || liveSession.state.project_id !== projectId) {
      throw new Error(`Le reçu ${requestId} confirme le projet, mais la session Desktop n’est plus pilotable; aucune nouvelle commande n’a été envoyée. ${JSON.stringify(reconciliation)}`);
    }
    return terminal;
  }
}

async function safeToolsTargets() {
  try {
    const inventory = await targets(executable, 'tools');
    return inventory.targets.map(({ id, url }) => ({ id, url })).sort((a, b) => a.id.localeCompare(b.id));
  } catch (error) {
    if (/sans endpoint CDP actif/u.test(error.message)) return [];
    throw error;
  }
}

function stableToolsTargets(targetsBeforeOrAfter) {
  return targetsBeforeOrAfter.map(({ id, url }) => {
    const parsed = new URL(url);
    // Desktop may append the active project and CapCut draft claims after
    // project selection. Those identify the context; they do not navigate the
    // Tools page or change its selected tool.
    parsed.searchParams.delete('projectId');
    parsed.searchParams.delete('capcutDraftId');
    return { id, url: parsed.href };
  }).sort((a, b) => a.id.localeCompare(b.id));
}

async function safeCanvasRendererTargets() {
  try {
    const inventory = await targets(executable, 'canvas_renderer');
    return inventory.targets.map(({ id, url }) => ({ id, url })).sort((a, b) => a.id.localeCompare(b.id));
  } catch (error) {
    if (/sans endpoint CDP actif/u.test(error.message)) return [];
    throw error;
  }
}

async function readReportStatus(file) {
  try { return JSON.parse(await readFile(file, 'utf8')).status ?? null; }
  catch (error) {
    if (error.code === 'ENOENT' || error instanceof SyntaxError) return null;
    throw error;
  }
}

function runLocal(executablePath, args, timeout = 120_000) {
  const result = spawnSync(executablePath, args, { encoding: 'utf8', windowsHide: true, timeout, maxBuffer: 2 * 1024 * 1024 });
  if (result.error || result.status !== 0) {
    throw new Error(`${path.basename(executablePath)} a échoué: ${result.error?.message || String(result.stderr || result.stdout || `code ${result.status}`).slice(-3_000)}`);
  }
  return result.stdout;
}

function runRawLocal(executablePath, args, timeout = 30_000) {
  const result = spawnSync(executablePath, args, { encoding: null, windowsHide: true, timeout, maxBuffer: 2 * 1024 * 1024 });
  if (result.error || result.status !== 0) {
    throw new Error(`${path.basename(executablePath)} a échoué: ${result.error?.message || String(result.stderr || `code ${result.status}`).slice(-3_000)}`);
  }
  return result.stdout;
}

function sampleCenterRgb(videoPath, timestampSeconds) {
  // H.264 yuv420 frames require an even crop; FFmpeg rounded 9x9 down to 8x8.
  const width = 10;
  const height = 10;
  const rgb = runRawLocal(ffmpeg, [
    '-hide_banner', '-loglevel', 'error', '-nostdin', '-i', videoPath,
    '-ss', String(timestampSeconds), '-map', '0:v:0', '-frames:v', '1',
    '-vf', `crop=${width}:${height}:(iw-${width})/2:(ih-${height})/2`,
    '-pix_fmt', 'rgb24', '-f', 'rawvideo', 'pipe:1',
  ]);
  if (!Buffer.isBuffer(rgb) || rgb.length !== width * height * 3) {
    throw new Error(`Échantillon RGB central incomplet à t=${timestampSeconds}s : ${rgb?.length ?? 'aucun'} octet.`);
  }
  const greenPixels = [];
  const allPixels = [];
  for (let offset = 0; offset < rgb.length; offset += 3) {
    const pixel = [rgb[offset], rgb[offset + 1], rgb[offset + 2]];
    allPixels.push(pixel);
    if (pixel[1] >= 150 && pixel[1] - pixel[0] >= 75 && pixel[1] - pixel[2] >= 35) greenPixels.push(pixel);
  }
  return { timestamp_seconds: timestampSeconds, crop: `${width}x${height} RGB24 au centre`, green_pixel_count: greenPixels.length, sample_pixels: allPixels };
}

async function sha256FileWithProgress(file, label, timeoutMs = 180_000) {
  const metadata = await statFile(file);
  const relative = path.relative(output, file);
  const startedAt = Date.now();
  const hash = createHash('sha256');
  const stream = createReadStream(file, { highWaterMark: 8 * 1024 * 1024 });
  let bytesRead = 0;
  let lastProgress = startedAt;
  await stageProgress('hash_started', { label, path: relative, size_bytes: metadata.size, timeout_ms: timeoutMs });
  const timer = setTimeout(() => stream.destroy(new Error(`Délai de ${timeoutMs} ms dépassé en calculant SHA-256 de ${relative}.`)), timeoutMs);
  try {
    for await (const chunk of stream) {
      hash.update(chunk);
      bytesRead += chunk.length;
      const now = Date.now();
      if (now - lastProgress >= 10_000) {
        lastProgress = now;
        await stageProgress('hash_progress', { label, path: relative, bytes_read: bytesRead, size_bytes: metadata.size, elapsed_ms: now - startedAt });
      }
    }
    const digest = hash.digest('hex');
    await stageProgress('hash_completed', { label, path: relative, size_bytes: metadata.size, bytes_read: bytesRead, duration_ms: Date.now() - startedAt, sha256: digest });
    return digest;
  } catch (error) {
    await stageProgress('hash_failed', { label, path: relative, size_bytes: metadata.size, bytes_read: bytesRead, duration_ms: Date.now() - startedAt, error: error.message });
    throw error;
  } finally {
    clearTimeout(timer);
  }
}

async function inventoryRuntimeTree(directory) {
  const files = [];
  async function walk(current) {
    for (const entry of await readdir(current, { withFileTypes: true })) {
      const fullPath = path.join(current, entry.name);
      if (entry.isSymbolicLink()) throw new Error(`Lien symbolique interdit dans le runtime CEF de staging : ${fullPath}`);
      if (entry.isDirectory()) await walk(fullPath);
      else if (entry.isFile()) files.push(fullPath);
      else throw new Error(`Type de fichier inattendu dans le runtime CEF : ${fullPath}`);
    }
  }
  await walk(directory);
  files.sort((a, b) => path.relative(directory, a).localeCompare(path.relative(directory, b)));
  const inventoryHash = createHash('sha256');
  let totalBytes = 0;
  for (const file of files) {
    const relative = path.relative(directory, file).replaceAll(path.sep, '/');
    const stat = await statFile(file);
    if (stat.nlink > 1) throw new Error(`Fichier runtime partagé hors du dossier de staging : ${file}`);
    totalBytes += stat.size;
    inventoryHash.update(`${relative}\0${stat.size}\n`);
  }
  return { algorithm: 'sha256-path-size-inventory-only', digest: inventoryHash.digest('hex'), file_count: files.length, total_bytes: totalBytes };
}

async function prepareStagedRuntime() {
  const startedAt = Date.now();
  await stageProgress('runtime_stage_started', { mode: resumeStagedApp ? 'resume-staged-copy' : 'fresh-copy' });
  if (resumeStagedApp) {
    const [stagedExecutable, sourceExecutableStat] = await Promise.all([statFile(executable), statFile(sourceExecutable)]);
    if (!stagedExecutable.isFile() || stagedExecutable.size !== sourceExecutableStat.size) {
      throw new Error('L’exécutable staging ne correspond pas en taille au binaire source pour la reprise.');
    }
    const sourceExecutableHash = await sha256FileWithProgress(sourceExecutable, 'resume-source-executable');
    const stagedExecutableHash = await sha256FileWithProgress(executable, 'resume-staged-executable');
    if (sourceExecutableHash !== stagedExecutableHash) throw new Error('L’exécutable staging ne correspond pas au binaire source pour la reprise.');
    await access(path.join(cefRuntimeDirectory, 'runtime.json'));
    await stageProgress('runtime_copy_reused', { executable_size_bytes: stagedExecutable.size, executable_sha256: stagedExecutableHash, runtime_directory: path.relative(output, cefRuntimeDirectory) });
  } else {
    await mkdir(stagedAppDirectory);
    await stageProgress('executable_copy_started', { path: path.relative(output, executable) });
    await copyFile(sourceExecutable, executable);
    await stageProgress('executable_copy_completed', { path: path.relative(output, executable), size_bytes: (await statFile(executable)).size });
  }
  let runtimeSource = sourceRuntimeDirectory;
  try { await access(path.join(runtimeSource, 'cef', '154.0.34', 'runtime.json')); }
  catch (error) {
    if (error.code !== 'ENOENT') throw error;
    runtimeSource = developmentRuntimeDirectory;
  }
  if (!resumeStagedApp) {
    const cefRuntimeSource = path.join(runtimeSource, 'cef', '154.0.34');
    await access(path.join(cefRuntimeSource, 'runtime.json'));
    await mkdir(path.dirname(cefRuntimeDirectory), { recursive: true });
    await stageProgress('runtime_copy_started', { source: cefRuntimeSource, destination: path.relative(output, cefRuntimeDirectory) });
    await cp(cefRuntimeSource, cefRuntimeDirectory, { recursive: true, errorOnExist: true, force: false });
    await stageProgress('runtime_copy_completed', { source: cefRuntimeSource, destination: path.relative(output, cefRuntimeDirectory) });
  }
  const sourceBundle = path.join(path.dirname(sourceExecutable), 'bundle.json');
  let sourceBundleManifest;
  try {
    sourceBundleManifest = JSON.parse(await readFile(sourceBundle, 'utf8'));
    if (!resumeStagedApp) await copyFile(sourceBundle, path.join(stagedAppDirectory, 'bundle.json'));
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
  }

  const resolvedCefRuntime = await realpath(cefRuntimeDirectory);
  const runtimeRelative = path.relative(resolvedOutputDirectory, resolvedCefRuntime);
  if (!runtimeRelative || runtimeRelative === '..' || runtimeRelative.startsWith(`..${path.sep}`) || path.isAbsolute(runtimeRelative)) {
    throw new Error(`Refus d’appliquer l’ACL : le runtime CEF résolu sort du dossier de smoke (${resolvedCefRuntime}).`);
  }

  const runtimeManifestPath = path.join(cefRuntimeDirectory, 'runtime.json');
  const runtimeManifest = JSON.parse(await readFile(runtimeManifestPath, 'utf8'));
  const runtimeManifestSha256 = await sha256FileWithProgress(runtimeManifestPath, 'runtime-manifest', 30_000);
  if (sourceBundleManifest?.runtime?.sha256 && sourceBundleManifest.runtime.sha256 !== runtimeManifestSha256) {
    throw new Error('Le runtime.json copié ne correspond pas au hash déclaré par bundle.json.');
  }
  if (!sourceBundleManifest) {
    const smokeBundle = {
      schema_version: 1,
      protocol_version: 5,
      runtime_storage: 'work-smoke-copy',
      runtime: { path: 'runtime/cef/154.0.34/runtime.json', sha256: runtimeManifestSha256 },
      development_distribution_root: root,
    };
    try { await access(path.join(stagedAppDirectory, 'bundle.json')); }
    catch (error) {
      if (error.code !== 'ENOENT') throw error;
      await writeFile(path.join(stagedAppDirectory, 'bundle.json'), `${JSON.stringify(smokeBundle, null, 2)}\n`, { flag: 'wx' });
    }
  }
  const stagedBundlePath = path.join(stagedAppDirectory, 'bundle.json');
  const stagedBundle = JSON.parse(await readFile(stagedBundlePath, 'utf8'));
  const stagedBundleRuntimePath = path.resolve(stagedAppDirectory, stagedBundle.runtime?.path || '');
  const stagedBundleRuntimeRelative = path.relative(stagedAppDirectory, stagedBundleRuntimePath);
  if (!stagedBundleRuntimeRelative || stagedBundleRuntimeRelative === '..'
    || stagedBundleRuntimeRelative.startsWith(`..${path.sep}`) || path.isAbsolute(stagedBundleRuntimeRelative)
    || await realpath(stagedBundleRuntimePath) !== await realpath(runtimeManifestPath)
    || stagedBundle.runtime?.sha256 !== runtimeManifestSha256) {
    throw new Error('Le bundle.json staging ne désigne pas le runtime CEF staging validé.');
  }
  const stagedBundleSha256 = await sha256FileWithProgress(stagedBundlePath, 'staged-bundle-manifest', 30_000);
  if (sourceBundleManifest) {
    const sourceBundleSha256 = await sha256FileWithProgress(sourceBundle, 'source-bundle-manifest', 30_000);
    if (sourceBundleSha256 !== stagedBundleSha256) throw new Error('Le bundle.json staging diffère du manifeste source.');
  }
  report.staged_bundle = { path: path.relative(output, stagedBundlePath), sha256: stagedBundleSha256, runtime: stagedBundle.runtime };
  const manifestFileHashes = {};
  const manifestFiles = Object.entries(runtimeManifest.files || {});
  if (manifestFiles.length === 0) throw new Error('runtime.json ne contient aucun hash de binaire CEF à vérifier.');
  for (const [name, expectedHash] of manifestFiles) {
    if (path.basename(name) !== name || typeof expectedHash !== 'string') throw new Error(`Entrée non sûre dans runtime.json : ${name}`);
    const actualHash = await sha256FileWithProgress(path.join(cefRuntimeDirectory, name), `cef-binary:${name}`);
    manifestFileHashes[name] = { expected: expectedHash, actual: actualHash, matches: expectedHash === actualHash };
    if (expectedHash !== actualHash) throw new Error(`Le binaire CEF ${name} ne correspond pas à runtime.json.`);
  }

  const runtimeInventory = await inventoryRuntimeTree(cefRuntimeDirectory);
  if (runtimeInventory.file_count === 0) throw new Error('Le runtime CEF staging est vide.');
  await stageProgress('runtime_inventory_completed', runtimeInventory);

  const systemRoot = process.env.SystemRoot || process.env.windir || 'C:\\Windows';
  const icacls = path.join(systemRoot, 'System32', 'icacls.exe');
  const helperPath = path.join(cefRuntimeDirectory, 'track-content-browser.exe');
  const localeDirectory = path.join(cefRuntimeDirectory, 'locales');
  const localeFileEntry = (await readdir(localeDirectory, { withFileTypes: true })).find((entry) => entry.isFile() && entry.name.toLowerCase().endsWith('.pak'));
  if (!localeFileEntry) throw new Error('Le runtime CEF ne contient aucun fichier locales/*.pak à vérifier.');
  const localeFile = path.join(localeDirectory, localeFileEntry.name);
  await stageProgress('acl_before_capture_started', { targets: ['runtime', 'helper', 'locale'] });
  const aclBefore = {
    runtime: runLocal(icacls, [cefRuntimeDirectory]),
    helper: runLocal(icacls, [helperPath]),
    locale: runLocal(icacls, [localeFile]),
  };
  await stageProgress('acl_apply_started', { path: path.relative(output, cefRuntimeDirectory), sid: 'S-1-15-2-2', access: 'read-execute' });
  const aclChange = await grantCefRuntimeSandboxReadAccess(cefRuntimeDirectory);
  await stageProgress('acl_apply_completed', { path: path.relative(output, cefRuntimeDirectory), sid: aclChange.sid, access: aclChange.access });
  await stageProgress('acl_after_capture_started', { targets: ['runtime', 'helper', 'locale'] });
  const aclAfter = {
    runtime: runLocal(icacls, [cefRuntimeDirectory]),
    helper: runLocal(icacls, [helperPath]),
    locale: runLocal(icacls, [localeFile]),
  };
  const restrictedReadAce = /(?:\*?S-1-15-2-2|ALL RESTRICTED APPLICATION PACKAGES).*?\(RX\)/iu;
  for (const [label, outputText] of Object.entries(aclAfter)) {
    if (!restrictedReadAce.test(outputText)) throw new Error(`icacls ne confirme pas l’ACE LPAC lecture/exécution sur ${label}.`);
  }
  report.runtime_sandbox_acl = {
    scope: resolvedCefRuntime,
    scope_within_smoke_output: true,
    runtime_source_directory: runtimeSource,
    sid: aclChange.sid,
    access: aclChange.access,
    targets_verified: { runtime: cefRuntimeDirectory, helper: helperPath, locale: localeFile },
    before: aclBefore,
    after: aclAfter,
    runtime_manifest_sha256: runtimeManifestSha256,
    manifest_binary_hashes: manifestFileHashes,
    runtime_inventory: runtimeInventory,
    integrity_note: 'Hashes de contenu vérifiés une fois avant ACL pour runtime.json et les binaires listés; icacls ne réécrit pas le contenu. L’inventaire après copie porte uniquement sur chemin + taille.',
  };
  report.checks.push({
    name: 'ACL LPAC limitée au runtime CEF copié sous work/<run>',
    passed: true,
    detail: { scope: resolvedCefRuntime, sid: aclChange.sid, access: aclChange.access, runtime_inventory: runtimeInventory },
    at: new Date().toISOString(),
  });
  await stageProgress('runtime_stage_completed', { duration_ms: Date.now() - startedAt, runtime_inventory: runtimeInventory });
}

async function smokeGenericCanvasWebCodecs(projectId, audioSource) {
  const rawPath = path.join(output, 'generic-canvas-webcodecs.h264');
  const mp4Path = path.join(output, 'generic-canvas-webcodecs.mp4');
  const runId = `canvas-smoke-${randomUUID()}`;
  const context = await desktopCanvasContext(projectId, 'cef_osr', runId);
  if (!context.canvasRendererTargetId) throw new Error('CanvasRenderer target is absent for the generic WebCodecs smoke.');
  const token = randomBytes(24).toString('hex');
  const action = 'render';
  const routeIdentity = { token, projectId, runId, renderer: 'canvas-webcodecs', action };
  const route = new URLSearchParams({ token, projectId, runId, renderer: 'canvas-webcodecs', action, renderMode: 'cef_osr', tcRenderer: '1' });
  const html = `<!doctype html><meta charset="utf-8"><title>Canvas WebCodecs smoke</title>
<canvas id="frame" width="360" height="640"></canvas><pre id="status">starting</pre>
<script>
(() => {
  const status = document.getElementById('status');
  const canvas = document.getElementById('frame');
  const context = canvas.getContext('2d', { alpha: false });
  const route = ${JSON.stringify(route.toString())};
  let failed = false;
  const sendFailure = async (error) => {
    if (failed) return;
    failed = true;
    try { await fetch('/error?' + route, { method: 'POST', body: String(error?.stack || error) }); } catch {}
    status.textContent = 'error: ' + String(error?.message || error);
  };
  const run = async () => {
    try {
      if (document.visibilityState !== 'visible' || typeof VideoEncoder !== 'function') throw new Error('OSR page is hidden or WebCodecs is unavailable');
      const config = { codec: 'avc1.42001E', width: 360, height: 640, bitrate: 900000, framerate: 30, avc: { format: 'annexb' } };
      const support = await VideoEncoder.isConfigSupported(config);
      if (!support.supported) throw new Error('CEF does not support the requested H.264 encoder configuration');
      const chunks = [];
      const encoder = new VideoEncoder({
        output(chunk) { const bytes = new Uint8Array(chunk.byteLength); chunk.copyTo(bytes); chunks.push(bytes); },
        error(error) { void sendFailure(error); },
      });
      encoder.configure(config);
      for (let index = 0; index < 240; index += 1) {
        if (document.visibilityState !== 'visible') throw new Error('OSR visibility changed during encoding');
        context.fillStyle = 'rgb(12, 22, 42)'; context.fillRect(0, 0, 360, 640);
        context.fillStyle = 'hsl(' + (index * 3 % 360) + ' 72% 54%)';
        context.fillRect(24 + (index * 7 % 220), 120 + (index * 5 % 360), 96, 96);
        context.fillStyle = '#ffffff'; context.font = 'bold 64px Arial'; context.fillText(String(index), 30, 80);
        const frame = new VideoFrame(canvas, { timestamp: Math.round(index * 1000000 / 30), duration: Math.round(1000000 / 30) });
        encoder.encode(frame, { keyFrame: index === 0 || index % 30 === 0 });
        frame.close();
        status.textContent = (index + 1) + '/240';
        while (encoder.encodeQueueSize > 4) await new Promise((resolve) => setTimeout(resolve, 5));
      }
      await encoder.flush(); encoder.close();
      const bytes = chunks.reduce((total, chunk) => total + chunk.byteLength, 0);
      if (bytes < 1024) throw new Error('H.264 encoder produced an empty stream');
      const body = new Blob(chunks, { type: 'application/octet-stream' });
      const response = await fetch('/upload?' + route, { method: 'POST', headers: { 'X-Render-Visibility': document.visibilityState }, body });
      if (!response.ok) throw new Error('Local H.264 upload failed: HTTP ' + response.status);
      status.textContent = 'uploaded ' + bytes;
    } catch (error) { await sendFailure(error); }
  };
  void run();
})();
</script>`;
  let uploaded = false;
  let failure = '';
  let browserVisibility = '';
  const server = createServer(async (request, response) => {
    try {
      const url = new URL(request.url || '/', 'http://127.0.0.1');
      if (url.searchParams.get('token') !== token
        || url.searchParams.get('projectId') !== projectId
        || url.searchParams.get('runId') !== runId
        || url.searchParams.get('renderer') !== 'canvas-webcodecs'
        || url.searchParams.get('action') !== action
        || url.searchParams.get('renderMode') !== 'cef_osr'
        || url.searchParams.get('tcRenderer') !== '1') {
        response.writeHead(403); response.end('Invalid render identity'); return;
      }
      if (request.method === 'GET' && url.pathname === '/') {
        response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' });
        response.end(html); return;
      }
      if (request.method === 'POST' && url.pathname === '/error') {
        const chunks = []; let length = 0;
        for await (const chunk of request) { length += chunk.length; if (length > 16_000) throw new Error('Encoder diagnostic exceeds limit'); chunks.push(chunk); }
        failure = Buffer.concat(chunks).toString('utf8').slice(0, 2_000);
        response.writeHead(204); response.end(); return;
      }
      if (request.method === 'POST' && url.pathname === '/upload') {
        const chunks = []; let length = 0;
        for await (const chunk of request) { length += chunk.length; if (length > 64 * 1024 * 1024) throw new Error('H.264 smoke stream exceeds limit'); chunks.push(chunk); }
        if (length < 1024) throw new Error('H.264 smoke stream is empty');
        await writeFile(rawPath, Buffer.concat(chunks, length), { flag: 'wx' });
        browserVisibility = String(request.headers['x-render-visibility'] || '');
        uploaded = true;
        response.writeHead(204); response.end(); return;
      }
      response.writeHead(404); response.end('Not found');
    } catch (error) {
      failure ||= error instanceof Error ? error.message : String(error);
      if (!response.headersSent) response.writeHead(500);
      response.end('Smoke route failed');
    }
  });
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
  let browser;
  try {
    await stageProgress('generic_canvas_page_open_started', { project_id: projectId, render_target_id: context.canvasRendererTargetId });
    browser = await openDesktopCanvasPage(context, `http://127.0.0.1:${server.address().port}/`, {
      mode: 'cef_osr',
      offscreenIdentity: routeIdentity,
    });
    await stageProgress('generic_canvas_page_open_completed', {
      render_mode: browser.renderMode,
      render_target_id: browser.targetId,
      renderer_host_target_id: context.canvasRendererTargetId,
      visibility: browser.visibilityState || null,
    });
    const deadline = Date.now() + 120_000;
    while (!uploaded && !failure && Date.now() < deadline) {
      browser.assertAlive();
      await delay(100);
    }
    if (failure) throw new Error(`Generic Canvas/WebCodecs encoder failed: ${failure}`);
    if (!uploaded) throw new Error('Generic Canvas/WebCodecs encoder did not finish within 120 seconds.');
    await stageProgress('generic_canvas_upload_completed', {
      path: path.relative(output, rawPath),
      size_bytes: (await statFile(rawPath)).size,
      visibility: browserVisibility,
    });
  } finally {
    try { await browser?.close(); }
    finally {
      try {
        await stageProgress('generic_canvas_lease_release_started', { project_id: projectId, lease_id: context.rendererLeaseId }).catch(() => {});
        await context.releaseRendererLease();
        await stageProgress('generic_canvas_lease_release_completed', { project_id: projectId, lease_id: context.rendererLeaseId }).catch(() => {});
      } finally {
        await stageProgress('generic_canvas_server_close_started').catch(() => {});
        await closeSmokeHttpServer(server);
        await stageProgress('generic_canvas_server_close_completed').catch(() => {});
      }
    }
  }

  await stageProgress('generic_canvas_mux_started', { raw_bytes: (await statFile(rawPath)).size });
  runLocal(ffmpeg, [
    '-hide_banner', '-loglevel', 'error', '-nostdin', '-y', '-framerate', '30', '-f', 'h264', '-i', rawPath,
    '-i', audioSource, '-map', '0:v:0', '-map', '1:a:0', '-c:v', 'copy', '-c:a', 'aac', '-b:a', '96k', '-ac', '2', '-t', '8', mp4Path,
  ]);
  await stageProgress('generic_canvas_mux_completed', { path: path.relative(output, mp4Path), size_bytes: (await statFile(mp4Path)).size });
  await stageProgress('generic_canvas_ffprobe_started');
  const probeResult = JSON.parse(runLocal(ffprobe, ['-v', 'error', '-count_frames', '-show_streams', '-show_format', '-of', 'json', mp4Path]));
  await stageProgress('generic_canvas_ffprobe_completed');
  const video = probeResult.streams?.find((stream) => stream.codec_type === 'video');
  const audio = probeResult.streams?.find((stream) => stream.codec_type === 'audio');
  const videoFrames = Number(video?.nb_read_frames || video?.nb_frames || 0);
  const [fpsNumerator, fpsDenominator] = String(video?.avg_frame_rate || '').split('/').map(Number);
  const videoFps = fpsNumerator / fpsDenominator;
  const stillMinimized = await probeCommand('minimized');
  const toolsAfter = await safeToolsTargets();
  const stateAfter = await sessionState();
  const result = {
    mode: browser?.renderMode || null,
    render_target_id: browser?.targetId || null,
    renderer_host_target_id: context.canvasRendererTargetId,
    visibility_during_encode: browserVisibility,
    output: path.relative(output, mp4Path),
    video: video && { codec: video.codec_name, width: Number(video.width), height: Number(video.height), fps: video.avg_frame_rate, frames: videoFrames },
    audio: audio && { codec: audio.codec_name, sample_rate: Number(audio.sample_rate), channels: Number(audio.channels) },
    duration_seconds: Number(probeResult.format?.duration),
    desktop_minimized_after_encode: stillMinimized.minimized === true,
    tools_targets_unchanged: JSON.stringify(stableToolsTargets(report.tools_targets_before)) === JSON.stringify(stableToolsTargets(toolsAfter))
      && stateAfter.screen === 'editing-studio',
  };
  report.generic_canvas_webcodecs = result;
  check('le rendu générique Canvas/WebCodecs encode 240 images dans OSR sans Tools',
    result.mode === 'cef_osr'
      && result.render_target_id && result.renderer_host_target_id
      && result.render_target_id !== result.renderer_host_target_id
      && result.visibility_during_encode === 'visible'
      && video?.codec_name === 'h264' && Number(video.width) === 360 && Number(video.height) === 640 && videoFrames === 240
      && Number.isFinite(videoFps) && Math.abs(videoFps - 30) <= 0.001 && Math.abs(result.duration_seconds - 8) <= 0.05
      && audio?.codec_name === 'aac' && Number(audio.sample_rate) === 48000 && Number(audio.channels) === 2
      && result.desktop_minimized_after_encode
      && result.tools_targets_unchanged,
    result);
  await stageProgress('generic_canvas_full_decode_started');
  runLocal(ffmpeg, ['-hide_banner', '-loglevel', 'error', '-nostdin', '-xerror', '-i', mp4Path, '-f', 'null', '-']);
  await stageProgress('generic_canvas_full_decode_completed');
  result.full_decode = 'ffmpeg exited 0 with -xerror';
  check('le MP4 générique Canvas/WebCodecs se décode entièrement', true, result.full_decode);
  report.proofs.generic_canvas_webcodecs = { status: 'passed', details: result };
}

async function initializeIsolatedRegistry() {
  await mkdir(data, { recursive: true });
  const databasePath = path.join(data, 'track-content.db');
  await writeFile(databasePath, Buffer.alloc(0), { flag: 'wx' });
  const registryEnv = {
    ...process.env,
    // The registry audit reads the configured CapCut roots, but only the
    // isolated Desktop database is writable during this setup phase.
    APPDATA: savedEnvironment.APPDATA || '',
    LOCALAPPDATA: savedEnvironment.LOCALAPPDATA || '',
    TRACK_CONTENT_PROJECT_SERVICES_NO_START: '1',
    TRACK_RESOURCE_SCHEDULER_DIR: schedulerDirectory,
  };
  if (!registryEnv.APPDATA && !registryEnv.LOCALAPPDATA) {
    throw new Error('Les racines CapCut locales sont absentes; synchronisation du registre refusée.');
  }
  const registrySyncTimeoutMs = 8 * 60_000;
  const registrySyncStartedAt = Date.now();
  await stageProgress('isolated_registry_sync_started', {
    command: 'projects list',
    timeout_ms: registrySyncTimeoutMs,
    isolated_desktop_data_dir: data,
  });
  // projects list performs the verified registry projection. Reuse its full
  // page below instead of immediately triggering the same expensive audit a
  // second time in this disposable profile.
  const page = await native(executable, ['projects', 'list', '0', '100'], {
    env: registryEnv,
    timeoutMs: registrySyncTimeoutMs,
  });
  await stageProgress('isolated_registry_sync_completed', {
    duration_ms: Date.now() - registrySyncStartedAt,
    total: page.total,
    synchronization_verified: page.synchronization?.verified === true,
  });
  const canonicalRoot = await realpath(path.join(root, 'project'));
  const database = new DatabaseSync(databasePath);
  try {
    const table = database.prepare("SELECT 1 AS present FROM sqlite_master WHERE type='table' AND name='app_settings'").get();
    if (!table?.present) throw new Error('La base isolée Desktop n’a pas créé app_settings.');
    database.prepare(`
      INSERT INTO app_settings(setting_key, value_json, updated_at_ms)
      VALUES('canonical_project_root', ?, ?)
      ON CONFLICT(setting_key) DO UPDATE SET value_json=excluded.value_json, updated_at_ms=excluded.updated_at_ms
    `).run(JSON.stringify(canonicalRoot), Date.now());
  } finally { database.close(); }
  report.registry_setup = {
    initialized_by: 'native projects list',
    initial_project_count: page.total,
    initial_synchronization: page.synchronization || null,
    canonical_root_read_only: canonicalRoot,
  };
  const project = (page.projects || []).find((candidate) => !candidate.archived);
  if (!project?.project_id) throw new Error('Aucun projet actif du registre canonique n’est disponible pour le profil de test.');
  report.registry_discovery = {
    source: 'canonical project files',
    total: page.total,
    synchronization_verified: page.synchronization?.verified === true,
    synchronization_error: page.synchronization?.error || null,
    canonical_root_read_only: canonicalRoot,
  };
  report.project = { folder_id: project.folder_id, project_id: project.project_id, title: project.title, source_files_opened: false };
  return project;
}

async function launchProbe() {
  await stageProgress('win32_probe_start_started', { directory: probeDirectory });
  probe = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', helper,
    '-Directory', probeDirectory, '-TimeoutSeconds', '1800'], {
    env: process.env, cwd: root, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'],
  });
  probeClosed = once(probe, 'close');
  probe.stdout.resume();
  probe.stderr.on('data', (chunk) => { probeStderr = (probeStderr + chunk.toString()).slice(-16_000); });
  probeRelease = await registerResourceProcess(probe.pid);
  await until('démarrage du probe Win32', async () => {
    try { await access(path.join(probeDirectory, 'ready.json')); return true; }
    catch (error) { if (error.code === 'ENOENT') return undefined; throw error; }
  }, 60_000);
  await stageProgress('win32_probe_ready', { pid: probe.pid, directory: probeDirectory });
}

async function launchDesktop() {
  await stageProgress('desktop_launch_started', { executable, pid_expected: 'new-child' });
  app = spawn(executable, [], { env: process.env, cwd: root, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
  if (!app.pid) throw new Error('Desktop n’a pas reçu de PID.');
  appPid = app.pid;
  appClosed = once(app, 'exit');
  app.stdout.resume();
  app.stderr.on('data', (chunk) => { appStderr = (appStderr + chunk.toString()).slice(-32_000); });
  appRelease = await registerResourceProcess(appPid);
  await probeCommand('root', { pid: appPid });
  const session = await until('session Desktop isolée', async () => {
    const status = await native(executable, ['desktop', 'status']);
    const owned = status.sessions?.find((entry) => (entry.process_id ?? entry.pid) === appPid);
    return owned ? await selectSession(executable, owned.session_id) : undefined;
  }, 45_000);
  sessionId = session.session_id;
  check('Desktop est la session isolée active sur Accueil', session.state.screen === 'home', { screen: session.state.screen, process_id: appPid });
  const stableSession = await waitForStableSessionHeartbeat();
  await stageProgress('session_heartbeat_stable', {
    session_id: sessionId,
    process_id: stableSession.process_id,
    updated_at_ms: stableSession.updated_at_ms,
    runtime_validation: stableSession.state.browser_profiles?.runtime?.runtime_identity_validation || null,
  });
  check('le heartbeat Desktop reste actif pendant la validation du runtime CEF', true, {
    process_id: stableSession.process_id,
    updated_at_ms: stableSession.updated_at_ms,
    state: stableSession.state.screen,
    runtime_identity_validation: stableSession.state.browser_profiles?.runtime?.runtime_identity_validation || null,
  });
}

async function createSyntheticVideo() {
  await mkdir(inputDirectory, { recursive: true });
  await access(ffmpeg);
  await access(ffprobe);
  const source = path.join(inputDirectory, 'synthetic-osr-source.mp4');
  const encoderResult = spawnSync(ffmpeg, ['-hide_banner', '-encoders'], { encoding: 'utf8', windowsHide: true, timeout: 15_000, maxBuffer: 2 * 1024 * 1024 });
  if (encoderResult.error || encoderResult.status !== 0) throw new Error(`Impossible de lire les encodeurs FFmpeg: ${encoderResult.error?.message || encoderResult.stderr}`);
  const encoders = `${encoderResult.stdout || ''}\n${encoderResult.stderr || ''}`;
  const videoEncoder = /\blibx264\b/u.test(encoders)
    ? ['-c:v', 'libx264', '-preset', 'ultrafast']
    : /\blibopenh264\b/u.test(encoders)
      ? ['-c:v', 'libopenh264', '-b:v', '2M']
      : null;
  if (!videoEncoder) throw new Error('Le FFmpeg embarqué ne fournit ni libx264 ni libopenh264 pour créer le média synthétique.');
  runLocal(ffmpeg, [
    '-hide_banner', '-loglevel', 'error', '-y',
    '-f', 'lavfi', '-i', 'testsrc2=size=360x640:rate=30',
    '-f', 'lavfi', '-i', 'sine=frequency=440:sample_rate=48000',
    '-t', '8', ...videoEncoder, '-pix_fmt', 'yuv420p',
    '-c:a', 'aac', '-b:a', '96k', '-shortest', source,
  ]);
  const probe = JSON.parse(runLocal(ffprobe, ['-v', 'error', '-count_frames', '-show_streams', '-show_format', '-of', 'json', source]));
  check('le média synthétique contient 240 images et une piste AAC',
    Number(probe.streams?.find((stream) => stream.codec_type === 'video')?.nb_read_frames) === 240
      && probe.streams?.some((stream) => stream.codec_type === 'audio' && stream.codec_name === 'aac'),
    { streams: probe.streams?.map(({ codec_type, codec_name, width, height, avg_frame_rate, nb_read_frames }) => ({ codec_type, codec_name, width, height, avg_frame_rate, nb_read_frames })) });
  return source;
}

async function runSmoke() {
  const projectServicesAreReady = await projectServicesReady();
  report.project_services = { ready: projectServicesAreReady, startup_allowed: false };
  await stageProgress('project_services_readiness_checked', report.project_services);
  await prepareStagedRuntime();
  await stageProgress('runtime_acl_stage_ready', { runtime_sandbox_acl: report.runtime_sandbox_acl });
  await mkdir(probeDirectory, { recursive: true });
  await Promise.all([userProfile, localAppData, roamingAppData, temporaryDirectory, data]
    .map((directory) => mkdir(directory, { recursive: true })));
  for (const directory of [userProfile, localAppData, roamingAppData, temporaryDirectory, data]) {
    const relative = path.relative(output, path.resolve(directory));
    if (!relative || relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
      throw new Error(`La racine de fixture sort du dossier de smoke : ${directory}`);
    }
  }
  await initializeIsolatedRegistry();
  await launchProbe();
  await launchDesktop();
  const project = report.project;
  await stageProgress('session_project_selection_started', { project_id: project.project_id, pid: appPid });
  await selectSmokeProject(project.project_id);
  await until('activation du projet dans le profil isolé', async () => {
    const state = await sessionState();
    return state.project_id === project.project_id ? state : undefined;
  }, 20_000);
  await stageProgress('session_project_selected', { project_id: project.project_id, pid: appPid });

  const idleRendererState = await sessionState();
  const idleSampleStarted = Date.now();
  for (let sample = 0; sample < 5; sample += 1) {
    const state = await sessionState();
    if (state.browser_workspaces?.canvas_renderer_target_id) {
      throw new Error('CanvasRenderer s’est démarré alors qu’aucune tâche Studio n’était en attente.');
    }
    await delay(300);
  }
  const rendererTargetsWhileIdle = await safeCanvasRendererTargets();
  const activeRenderTargetsWhileIdle = rendererTargetsWhileIdle.filter((target) => target.url.includes('tcRenderer=1'));
  report.canvas_renderer_idle = {
    host_target_id: idleRendererState.browser_workspaces?.canvas_renderer_target_id || null,
    renderer_targets: rendererTargetsWhileIdle,
    sampled_for_ms: Date.now() - idleSampleStarted,
    start_on_demand_expected: true,
  };
  check('CanvasRenderer reste inactif au repos et sera démarré à la demande',
    !report.canvas_renderer_idle.host_target_id && rendererTargetsWhileIdle.length === 0 && activeRenderTargetsWhileIdle.length === 0,
    report.canvas_renderer_idle);

  const source = await createSyntheticVideo();
  const createRequest = path.join(inputDirectory, 'timeline-create.json');
  await writeFile(createRequest, JSON.stringify({
    project_id: project.project_id,
    name: `Canvas OSR smoke ${randomUUID().slice(0, 8)}`,
    source_path: source,
  }), { flag: 'wx' });
  const timelineCreateStartedAt = Date.now();
  const timelineCreateTimeoutMs = 5 * 60_000;
  await stageProgress('timeline_create_started', {
    command: 'editing-studio timeline create',
    request: path.relative(output, createRequest),
    timeout_ms: timelineCreateTimeoutMs,
    inherited_resource_lease: true,
  });
  const created = await native(executable, ['editing-studio', 'timeline', 'create', createRequest], {
    env: resourceLeaseEnvironment(),
    timeoutMs: timelineCreateTimeoutMs,
  });
  await stageProgress('timeline_create_completed', {
    duration_ms: Date.now() - timelineCreateStartedAt,
    composition_id: created.composition?.composition_id || null,
    revision: created.composition?.revision ?? null,
  });
  let composition = created.composition;
  if (!composition?.composition_id || !Number.isInteger(composition.revision)) throw new Error('La composition synthétique n’a pas été créée.');
  const motionElement = {
    element_id: `osr-smoke-motion-${randomUUID()}`,
    label: 'OSR green reveal line',
    anchor: { kind: 'time', start_us: 0, end_us: 8_000_000, offset_us: 0 },
    style: { kind: 'accent', shape: 'line', color_hex: '#00FF00', thickness_px: 32, length_percent: 80 },
    x_percent: 50,
    y_percent: 50,
    keys: [
      { property: 'reveal_progress', frame: 0, value: 0, interpolation: 'hold' },
      { property: 'reveal_progress', frame: 15, value: 1, interpolation: 'linear' },
    ],
    note: 'Élément synthétique réservé à la qualification visuelle du smoke OSR.',
  };
  const motionRequestPath = path.join(inputDirectory, 'motion-element-add.json');
  await writeFile(motionRequestPath, JSON.stringify({
    schema_version: 2,
    project_id: project.project_id,
    composition_id: composition.composition_id,
    expected_revision: composition.revision,
    operations: [{ action: 'add_motion_element', element: motionElement }],
  }), { flag: 'wx' });
  const motionEdit = await native(executable, ['editing-studio', 'text-audio', 'edit', motionRequestPath]);
  composition = motionEdit.composition;
  const savedMotionElements = composition?.text_audio?.motion_elements || [];
  const savedMotion = savedMotionElements.find((element) => element.element_id === motionElement.element_id);
  check('la composition contient l’élément motion typé avant rendu', Boolean(savedMotion)
    && savedMotion.style?.kind === 'accent'
    && savedMotion.anchor?.kind === 'time'
    && savedMotion.keys?.length === 2, {
    composition_id: composition?.composition_id,
    revision: composition?.revision,
    motion_element_id: motionElement.element_id,
    saved_motion: savedMotion || null,
  });
  report.composition = {
    composition_id: composition.composition_id,
    revision: composition.revision,
    duration_us: composition.duration_us,
    synthetic_media: true,
    motion_element_ids: savedMotionElements.map((element) => element.element_id),
  };

  await submit(executable, { command: { action: 'studio_reveal', project_id: project.project_id, view: 'timeline' } }, { sessionId, agentId: 'canvas-osr-smoke' });
  await until('chargement de la timeline synthétique', async () => {
    const state = await sessionState();
    return state.screen === 'editing-studio'
      && state.studio?.project_id === project.project_id
      && state.timeline?.composition_id === composition.composition_id
      && state.timeline?.revision === composition.revision ? state : undefined;
  }, 30_000);

  report.tools_targets_before = await safeToolsTargets();
  const stateBeforePreview = await sessionState();
  check('le rendu Studio reste hors de la surface Outils',
    stateBeforePreview.screen === 'editing-studio'
      && stateBeforePreview.browser_surface !== 'tools',
    { screen: stateBeforePreview.screen, browser_surface: stateBeforePreview.browser_surface, targets: report.tools_targets_before });
  // Two samples prove the motion changes while avoiding a separate full MP4
  // decode for every frame in this integration fixture.
  const previewFrameTimesUs = [0, 1_000_000];
  await stageProgress('studio_osr_render_started', {
    project_id: project.project_id,
    composition_id: composition.composition_id,
    motion_element_count: savedMotionElements.length,
    frame_count: previewFrameTimesUs.length,
    render_mode: 'cef_osr',
  });
  const preview = await submit(executable, { command: {
    action: 'studio_preview',
    project_id: project.project_id,
    composition_id: composition.composition_id,
    expected_revision: composition.revision,
    start_us: 0,
    end_us: 8_000_000,
    frame_times_us: previewFrameTimesUs,
  } }, { sessionId, agentId: 'canvas-osr-smoke' });
  const renderReceipt = preview.result?.value;
  if (renderReceipt?.disposition !== 'preview_started' || typeof renderReceipt.report_path !== 'string') {
    throw new Error(`Desktop n’a pas démarré le preview : ${JSON.stringify(preview.result)}`);
  }
  await stageProgress('studio_osr_render_accepted', { run_id: renderReceipt.run_id || renderReceipt.runId, report_path: renderReceipt.report_path, pid: appPid });
  const rendererState = await until('démarrage à la demande de CanvasRenderer pour le preview Studio', async () => {
    const state = await sessionState();
    return state.browser_workspaces?.canvas_renderer_target_id ? state : undefined;
  }, 60_000);
  const rendererTargetId = rendererState.browser_workspaces.canvas_renderer_target_id;
  await stageProgress('canvas_renderer_started_on_demand', { target_id: rendererTargetId, project_id: project.project_id });
  check('CanvasRenderer démarre à la demande avec une cible CEF dédiée', Boolean(rendererTargetId), {
    canvas_renderer_target_id: rendererTargetId,
    tools_target_id: rendererState.browser_workspaces.tools_target_id,
  });
  const verifiedRuntimeState = await until('validation de contenu du runtime CEF par Desktop', async () => {
    const state = await sessionState();
    const runtime = state.browser_profiles?.runtime;
    if (runtime?.runtime_identity_validation === 'failed') return { state, runtime, failed: true };
    return runtime?.runtime_identity_validation === 'verified' ? { state, runtime } : undefined;
  }, 180_000);
  if (verifiedRuntimeState.failed) throw new Error(`Desktop a rejeté l’identité CEF : ${JSON.stringify(verifiedRuntimeState.runtime.runtime_identity)}`);
  const desktopRuntimeIdentity = verifiedRuntimeState.runtime.runtime_identity;
  const desktopRuntimeHashes = desktopRuntimeIdentity?.files || {};
  const desktopManifestHashes = report.runtime_sandbox_acl.manifest_binary_hashes;
  const runtimeHashesMatch = Object.entries(desktopManifestHashes).every(([name, hash]) =>
    hash.matches && desktopRuntimeHashes[name] === hash.expected);
  report.runtime_sandbox_acl.desktop_runtime_validation = {
    status: verifiedRuntimeState.runtime.runtime_identity_validation,
    identity: desktopRuntimeIdentity,
    manifest_hashes_match: runtimeHashesMatch,
  };
  check('Desktop a validé les mêmes hashes CEF avant le rendu', runtimeHashesMatch,
    report.runtime_sandbox_acl.desktop_runtime_validation);
  await stageProgress('desktop_runtime_identity_verified', report.runtime_sandbox_acl.desktop_runtime_validation);
  const minimizeRequestedAt = new Date().toISOString();
  await probeCommand('minimize');
  const minimized = await probeCommand('minimized');
  const minimizedAt = new Date().toISOString();
  report.minimized_before_render_completion = minimized.minimized === true;
  check('Desktop est réduit avant le précontrôle et la première image OSR', minimized.minimized === true, {
    ...minimized,
    requested_at: minimizeRequestedAt,
    minimized_at: minimizedAt,
  });

  const finalReportPath = path.resolve(renderReceipt.report_path);
  const dataRelative = path.relative(data, finalReportPath);
  if (!dataRelative || dataRelative === '..' || dataRelative.startsWith(`..${path.sep}`) || path.isAbsolute(dataRelative)) {
    throw new Error('Le rapport du preview est sorti du profil Desktop jetable.');
  }
  const previewRunId = renderReceipt.run_id || renderReceipt.runId;
  if (typeof previewRunId !== 'string' || !previewRunId) throw new Error('Le reçu du preview ne contient pas run_id.');
  const renderManifestPath = path.join(path.dirname(finalReportPath), `.${previewRunId}.manifest.json`);
  const renderManifestRead = await until('écriture du manifeste exact transmis au renderer OSR', async () => {
    try {
      const bytes = await readFile(renderManifestPath);
      try { return { bytes, value: JSON.parse(bytes.toString('utf8')) }; }
      catch (error) { if (error instanceof SyntaxError) return undefined; throw error; }
    } catch (error) { if (error.code === 'ENOENT') return undefined; throw error; }
  }, 120_000);
  const manifestMotionElements = renderManifestRead.value.text_audio?.motion_elements || [];
  const manifestMotion = manifestMotionElements.find((element) => element.element_id === motionElement.element_id);
  const renderManifestEvidence = {
    relative_path: path.relative(data, renderManifestPath),
    sha256: createHash('sha256').update(renderManifestRead.bytes).digest('hex'),
    project_id: renderManifestRead.value.project_id,
    composition_id: renderManifestRead.value.composition_id,
    revision: renderManifestRead.value.revision,
    motion_element_ids: manifestMotionElements.map((element) => element.element_id),
    expected_motion_element: manifestMotion || null,
  };
  report.proofs.studio_osr.render_manifest = renderManifestEvidence;
  check('le manifeste exact du rendu OSR contient l’élément motion attendu',
    renderManifestEvidence.project_id === project.project_id
      && renderManifestEvidence.composition_id === composition.composition_id
      && renderManifestEvidence.revision === composition.revision
      && Boolean(manifestMotion)
      && manifestMotion.style?.kind === 'accent'
      && manifestMotion.keys?.length === 2,
    renderManifestEvidence);
  const readRenderDebugEvents = async () => {
    try {
      return (await readFile(report.render_debug_log, 'utf8')).split(/\r?\n/u)
        .filter(Boolean).map((line) => JSON.parse(line));
    } catch (error) {
      if (error.code === 'ENOENT') return [];
      throw error;
    }
  };
  const preflight = await until('précontrôle CEF OSR accepté', async () => {
    const events = await readRenderDebugEvents();
    const failureEvent = events.find((event) => ['studio_render_error', 'osr_open_failed'].includes(event.stage));
    if (failureEvent) return { failureEvent };
    const acceptedEvent = events.find((event) => event.stage === 'studio_render_preflight_accepted');
    if (!acceptedEvent) return undefined;
    const firstFrame = events.find((event) => event.stage === 'studio_render_frame_progress');
    return { acceptedEvent, firstFrame };
  }, 30 * 60_000);
  if (preflight.failureEvent) {
    throw new Error(`Le précontrôle CEF OSR a échoué : ${JSON.stringify(preflight.failureEvent)}`);
  }
  if (preflight.firstFrame) {
    throw new Error('Le smoke a manqué la fenêtre de précontrôle avant la première image; la réduction n’a pas été validée.');
  }

  const firstFrameAfterMinimize = await until('première image CEF après réduction Desktop', async () => {
    const events = await readRenderDebugEvents();
    const failureEvent = events.find((event) => ['studio_render_error', 'osr_open_failed'].includes(event.stage));
    if (failureEvent) return { failureEvent };
    const frameEvent = events.find((event) => event.stage === 'studio_render_frame_progress');
    return frameEvent ? { frameEvent } : undefined;
  }, 30 * 60_000);
  if (firstFrameAfterMinimize.failureEvent) {
    throw new Error(`Le rendu CEF a échoué après la réduction : ${JSON.stringify(firstFrameAfterMinimize.failureEvent)}`);
  }
  const firstFrameAfterMinimizeMs = Date.parse(firstFrameAfterMinimize.frameEvent.at);
  if (firstFrameAfterMinimizeMs < Date.parse(minimizedAt)) {
    throw new Error('La première image CEF a été encodée avant la réduction Desktop.');
  }
  const reportStatusDuringRender = await readReportStatus(finalReportPath);
  report.minimized_render_state = {
    preflight_at: preflight.acceptedEvent.at,
    minimize_requested_at: minimizeRequestedAt,
    minimized_at: minimizedAt,
    first_frame_after_minimize: firstFrameAfterMinimize.frameEvent,
    report_status: reportStatusDuringRender,
  };
  check('le moteur CEF encode une image pendant que Desktop est réduit',
    app.exitCode === null
      && reportStatusDuringRender !== 'completed'
      && firstFrameAfterMinimizeMs >= Date.parse(minimizedAt),
    report.minimized_render_state);
  const finalOutcome = await until('fin du preview MP4', async () => {
    try {
      const value = JSON.parse(await readFile(finalReportPath, 'utf8'));
      if (value.status === 'completed') return { report: value };
      if (['error', 'failed', 'cancelled'].includes(value.status)) return { error: value };
      return undefined;
    } catch (error) { if (error.code !== 'ENOENT' && !(error instanceof SyntaxError)) throw error; }
    const state = await sessionState();
    const renderStatus = state.studio?.render_status;
    if (renderStatus?.error) return { error: { status: 'error', error: renderStatus.error, message: renderStatus.message } };
    return undefined;
  }, 600_000);
  if (finalOutcome.error) {
    report.studio_preview_failure = finalOutcome.error;
    throw new Error(`Le preview Studio s’est terminé en ${finalOutcome.error.status} : ${finalOutcome.error.error || 'erreur sans détail'}`);
  }
  const finalReport = finalOutcome.report;
  await stageProgress('studio_osr_render_completed', {
    run_id: finalReport.runId,
    mode: finalReport.renderMode,
    frame_count: finalReport.frameCount,
    duration_seconds: finalReport.durationSeconds,
  });
  report.preview = {
    status: finalReport.status,
    run_id: finalReport.runId,
    render_mode: finalReport.renderMode,
    render_surface: finalReport.renderSurface,
    render_target_id: finalReport.renderTargetId,
    renderer_host_target_id: finalReport.rendererHostTargetId,
    renderer_visibility_state: finalReport.rendererVisibilityState,
    frame_count: finalReport.frameCount,
    duration_seconds: finalReport.durationSeconds,
    resolution: finalReport.resolution,
    frame_rate: finalReport.frameRate,
    audio_tracks: finalReport.audioTracks?.length,
    ffprobe_version: finalReport.ffprobeVersion,
  };
  check('le reçu confirme OSR sans fallback Outils', finalReport.renderMode === 'cef_osr'
    && finalReport.renderSurface === 'canvas_renderer_cef'
    && finalReport.renderTargetId && finalReport.rendererHostTargetId
    && finalReport.renderTargetId !== finalReport.rendererHostTargetId
    && finalReport.rendererVisibilityState === 'visible', report.preview);
  const offscreenAtRest = await until('remise au repos native de la cible OSR après libération du bail', async () => {
    const inventory = await targets(executable, 'canvas_renderer');
    const target = inventory.targets.find((item) => item.url === 'about:blank#track-content-offscreen-renderer-v1'
      && item.id !== rendererTargetId);
    if (!target) return undefined;
    const page = await connectPage(executable, 'canvas_renderer', target.id, inventory);
    try {
      const result = await page.send('Runtime.evaluate', {
        expression: '({href:location.href,readyState:document.readyState,visibilityState:document.visibilityState})',
        returnByValue: true,
      });
      return result.result?.value;
    } finally { page.close(); }
  }, 15_000);
  report.canvas_renderer_after_release = offscreenAtRest;
  check('la libération native remet la cible OSR au slot vide caché',
    offscreenAtRest?.href === 'about:blank#track-content-offscreen-renderer-v1'
      && offscreenAtRest.readyState === 'complete'
      && offscreenAtRest.visibilityState === 'hidden', offscreenAtRest);
  check('Desktop est resté sur Editing Studio', (await sessionState()).screen === 'editing-studio', await sessionState());
  report.tools_targets_after = await safeToolsTargets();
  check('la surface Outils garde le même target, la même route et le même outil',
    JSON.stringify(stableToolsTargets(report.tools_targets_before)) === JSON.stringify(stableToolsTargets(report.tools_targets_after))
      && (await sessionState()).screen === 'editing-studio',
    { before: report.tools_targets_before, after: report.tools_targets_after });

  const mp4 = path.resolve(finalReport.renderedVideo?.path || '');
  const mp4Relative = path.relative(data, mp4);
  if (!mp4Relative || mp4Relative === '..' || mp4Relative.startsWith(`..${path.sep}`) || path.isAbsolute(mp4Relative)) {
    throw new Error('Le MP4 rendu est absent du profil Desktop jetable.');
  }
  const externalProbe = JSON.parse(runLocal(ffprobe, [
    '-v', 'error', '-count_frames', '-show_streams', '-show_format', '-of', 'json', mp4,
  ]));
  const video = externalProbe.streams?.find((stream) => stream.codec_type === 'video');
  const audio = externalProbe.streams?.find((stream) => stream.codec_type === 'audio');
  report.ffprobe = {
    duration_seconds: Number(externalProbe.format?.duration),
    video: video && { codec: video.codec_name, width: Number(video.width), height: Number(video.height), fps: video.avg_frame_rate, decoded_frames: Number(video.nb_read_frames || video.nb_frames) },
    audio: audio && { codec: audio.codec_name, sample_rate: Number(audio.sample_rate), channels: Number(audio.channels) },
  };
  const expectedFps = finalReport.frameRate.numerator / finalReport.frameRate.denominator;
  check('FFprobe confirme durée, dimensions, cadence, nombre d’images et audio AAC',
    video?.codec_name === 'h264'
      && Number(video.width) === finalReport.resolution.width
      && Number(video.height) === finalReport.resolution.height
      && Math.abs(Number(video.avg_frame_rate.split('/')[0]) / Number(video.avg_frame_rate.split('/')[1]) - expectedFps) < 0.001
      && Number(video.nb_read_frames || video.nb_frames) === finalReport.frameCount
      && Math.abs(Number(externalProbe.format?.duration) - finalReport.durationSeconds) <= 0.05
      && audio?.codec_name === 'aac' && Number(audio.sample_rate) === 48000 && Number(audio.channels) === 2,
    report.ffprobe);
  check('les deux images ciblées du preview ont été exportées', finalReport.targetFrames?.length === 2
    && finalReport.targetFrames.every((frame) => Number(frame.sizeBytes) > 0), finalReport.targetFrames?.map(({ frameIndex, sizeBytes }) => ({ frameIndex, sizeBytes })));
  runLocal(ffmpeg, ['-hide_banner', '-loglevel', 'error', '-nostdin', '-xerror', '-i', mp4, '-f', 'null', '-']);
  report.full_decode = 'ffmpeg exited 0 with -xerror';
  check('le MP4 se décode entièrement avec FFmpeg', true, report.full_decode);
  const sourceAtStart = sampleCenterRgb(source, 0);
  const renderedAtStart = sampleCenterRgb(mp4, 0);
  const sourceAfterReveal = sampleCenterRgb(source, 1);
  const renderedAfterReveal = sampleCenterRgb(mp4, 1);
  report.proofs.studio_osr.motion_pixels = {
    expected_change: 'accent line invisible at 0 s, fully revealed at 1 s',
    source_at_start: sourceAtStart,
    rendered_at_start: renderedAtStart,
    source_after_reveal: sourceAfterReveal,
    rendered_after_reveal: renderedAfterReveal,
  };
  check('le pixel du rendu OSR confirme le changement motion entre 0 s et 1 s',
    renderedAfterReveal.green_pixel_count >= 16
      && renderedAfterReveal.green_pixel_count >= renderedAtStart.green_pixel_count + 12
      && renderedAfterReveal.green_pixel_count >= sourceAfterReveal.green_pixel_count + 12,
    report.proofs.studio_osr.motion_pixels);
  report.proofs.studio_osr.status = 'passed';
  report.proofs.studio_osr.preview = report.preview;
  report.proofs.studio_osr.ffprobe = report.ffprobe;
  report.proofs.studio_osr.motion_element_id = motionElement.element_id;
  await stageProgress('generic_canvas_webcodecs_render_started', { project_id: project.project_id, pid: appPid });
  await smokeGenericCanvasWebCodecs(project.project_id, source);
  await stageProgress('generic_canvas_webcodecs_render_completed', { proof: report.proofs.generic_canvas_webcodecs });
  const stillMinimized = await probeCommand('minimized');
  check('Desktop est resté réduit jusqu’à la fin du rendu', stillMinimized.minimized === true, stillMinimized);
  await probeCommand('restore');
  const restored = await until('restauration de la fenêtre Desktop après le rendu', async () => {
    const state = await probeCommand('minimized');
    return state.minimized === false ? state : undefined;
  }, 10_000);
  const stateAfterRestore = await sessionState();
  report.restored_after_render = {
    minimized: restored.minimized,
    screen: stateAfterRestore.screen,
    canvas_renderer_target_id: stateAfterRestore.browser_workspaces?.canvas_renderer_target_id || null,
  };
  check('la restauration conserve la session Studio et la cible CanvasRenderer',
    stateAfterRestore.screen === 'editing-studio'
      && stateAfterRestore.browser_workspaces?.canvas_renderer_target_id === rendererTargetId,
    report.restored_after_render);
  report.completed_at = new Date().toISOString();
}

async function closeFixture() {
  try { await stageProgress('cleanup_started', { app_pid: appPid || null, probe_pid: probe?.pid || null }); }
  catch (error) { cleanupReport.progress_write_error = error.message; }
  if (app && app.exitCode === null && probe && probe.exitCode === null) {
    try { await probeCommand('close', {}, 8_000); } catch (error) { cleanupReport.normal_close_error = error.message; }
    const closed = await Promise.race([appClosed.then((value) => value), delay(25_000).then(() => undefined)]);
    cleanupReport.normal_close = Array.isArray(closed) ? { exit_code: closed[0], signal: closed[1] } : null;
  }
  if (probe && probe.exitCode === null) {
    try {
      const snapshot = await probeCommand('snapshot', {}, 8_000);
      cleanupReport.fixture_processes_before_cleanup = snapshot.processes.filter((entry) => entry.alive).map(({ pid, executable }) => ({ pid, executable }));
    } catch (error) { cleanupReport.snapshot_before_cleanup_error = error.message; }
    const cleanupErrors = [];
    let remaining = [];
    const cleanupWaitStarted = Date.now();
    const cleanupDeadline = cleanupWaitStarted + 120_000;
    let cleanupAttempted = false;
    let lastCleanupProgressAt = cleanupWaitStarted;
    for (let attempt = 0; Date.now() < cleanupDeadline; attempt += 1) {
      if (!cleanupAttempted) {
        cleanupAttempted = true;
        try {
          const result = await probeCommand('cleanup', {}, 15_000);
          cleanupReport.killed_pids = [...new Set([...(cleanupReport.killed_pids || []), ...(result.killed_pids || [])])];
        } catch (error) { cleanupErrors.push(error.message); }
      }
      try {
        const snapshot = await probeCommand('snapshot', {}, 8_000);
        remaining = snapshot.processes.filter((entry) => entry.alive).map(({ pid, executable }) => ({ pid, executable }));
        cleanupReport.fixture_processes_after_cleanup = remaining;
        if (remaining.length === 0) break;
      } catch (error) { cleanupErrors.push(`snapshot final: ${error.message}`); }
      const now = Date.now();
      if (now - lastCleanupProgressAt >= 10_000) {
        lastCleanupProgressAt = now;
        try { await stageProgress('cleanup_waiting_for_owned_process_exit', { elapsed_ms: now - cleanupWaitStarted, remaining }); }
        catch (error) { cleanupReport.progress_write_error = error.message; }
      }
      await delay(1_000);
    }
    cleanupReport.cleanup_errors = [...new Set(cleanupErrors)];
    cleanupReport.cleanup_verified = remaining.length === 0;
    cleanupReport.cleanup_wait_ms = Date.now() - cleanupWaitStarted;
    try { await probeCommand('stop', {}, 8_000); } catch (error) { cleanupReport.probe_stop_error = error.message; }
    await Promise.race([probeClosed, delay(3_000)]).catch(() => undefined);
  }
  if (appRelease) await appRelease();
  if (probeRelease) await probeRelease();
  cleanupReport.desktop_exited = !(cleanupReport.fixture_processes_after_cleanup || []).some((entry) => entry.pid === appPid);
  cleanupReport.probe_exited = !probe || probe.exitCode !== null;
  if (cleanupReport.cleanup_verified === false) {
    failure ||= new Error(`Le nettoyage n’a pas confirmé l’arrêt des processus fixture : ${JSON.stringify(cleanupReport.fixture_processes_after_cleanup)}`);
  }
  if (appStderr) cleanupReport.desktop_stderr_tail = appStderr;
  if (probeStderr) cleanupReport.probe_stderr_tail = probeStderr;
  try {
    await stageProgress('cleanup_completed', {
      app_pid: appPid || null,
      probe_pid: probe?.pid || null,
      cleanup_verified: cleanupReport.cleanup_verified ?? null,
      desktop_exited: cleanupReport.desktop_exited,
      probe_exited: cleanupReport.probe_exited,
      fixture_processes_after_cleanup: cleanupReport.fixture_processes_after_cleanup || [],
    });
  } catch (error) { cleanupReport.progress_write_error = error.message; }
}

async function preserveCefDiagnostics() {
  if (!failure) return;
  const diagnostics = path.join(output, 'diagnostics', 'cef-attempt-logs');
  const copied = [];
  async function copyAttemptLogs(source, destination) {
    let entries;
    try { entries = await readdir(source, { withFileTypes: true }); }
    catch (error) { if (error.code === 'ENOENT') return; throw error; }
    for (const entry of entries) {
      const sourcePath = path.join(source, entry.name);
      const destinationPath = path.join(destination, entry.name);
      if (entry.isDirectory()) {
        await copyAttemptLogs(sourcePath, destinationPath);
      } else if (entry.isFile() && (entry.name.endsWith('.log') || /^component-.+\.json$/u.test(entry.name))) {
        await mkdir(destination, { recursive: true });
        await copyFile(sourcePath, destinationPath);
        copied.push(path.relative(output, destinationPath));
      }
    }
  }
  let profiles = [];
  try { profiles = await readdir(data, { withFileTypes: true }); }
  catch (error) { if (error.code !== 'ENOENT') throw error; }
  for (const profile of profiles.filter((entry) => entry.isDirectory())) {
    await copyAttemptLogs(
      path.join(data, profile.name, 'attempt-logs'),
      path.join(diagnostics, profile.name, 'attempt-logs'),
    );
  }
  cleanupReport.cef_diagnostics = copied;
}

try {
  await withResourceLease({
    profile: 'native-canvas-osr-render-smoke',
    memoryMiB: 1536,
    cpuThreads: 2,
    locks: ['native:cef-window-check', 'native-gui-diagnostic', 'native:editing-studio-media'],
  }, async () => {
    Object.assign(process.env, {
      USERPROFILE: userProfile,
      LOCALAPPDATA: localAppData,
      APPDATA: roamingAppData,
      TEMP: temporaryDirectory,
      TMP: temporaryDirectory,
      TRACK_CONTENT_DESKTOP_DATA_DIR: data,
      TRACK_CONTENT_DESKTOP_EXECUTABLE: executable,
      TRACK_CONTENT_DESKTOP_RUNTIME_DIR: runtimeDirectory,
      TRACK_CONTENT_RENDER_DEBUG_LOG: report.render_debug_log,
      TRACK_CONTENT_PROJECT_ROOT: path.join(root, 'project'),
      TRACK_CONTENT_PROJECT_SERVICES_NO_START: '1',
      TRACK_RESOURCE_SCHEDULER_DIR: schedulerDirectory,
      TRACK_GUI_PROJECT_STATE: 'empty',
      TRACK_GUI_INITIAL_SCREEN: 'home',
      TRACK_GUI_INITIAL_PANEL: 'agents',
    });
    delete process.env.TRACK_CONTENT_CEF_RENDER_MODE;
    // A parent lease must not leak into Desktop: its render worker acquires a
    // separate heavy-render lease sized for the actual encoder job.
    delete process.env.TRACK_CONTENT_RESOURCE_LEASE;
    try { await runSmoke(); }
    catch (error) { failure = error; report.error = error.stack || error.message; }
    finally {
      try { await closeFixture(); }
      finally { for (const key of Object.keys(process.env)) if (!Object.hasOwn(savedEnvironment, key)) delete process.env[key]; Object.assign(process.env, savedEnvironment); }
    }
  }, { waitTimeoutMs: 30_000, onWaiting: () => process.stdout.write('Attente des verrous GUI/CEF…\n') });
} catch (error) { failure ||= error; report.error = error.stack || error.message; }

try { await preserveCefDiagnostics(); }
catch (error) { cleanupReport.cef_diagnostics_error = error.message; }
if (failure) {
  cleanupReport.profile_preserved_for_diagnostics = true;
  cleanupReport.input_preserved_for_diagnostics = true;
  cleanupReport.probe_preserved_for_diagnostics = true;
} else {
  try { await removeTreeWithRetry(fixture); cleanupReport.profile_removed = true; } catch (error) { cleanupReport.profile_removed = false; cleanupReport.profile_cleanup_error = error.message; }
  try { await removeTreeWithRetry(inputDirectory); cleanupReport.input_removed = true; } catch (error) { cleanupReport.input_removed = false; cleanupReport.input_cleanup_error = error.message; }
  try { await removeTreeWithRetry(probeDirectory); cleanupReport.probe_removed = true; } catch (error) { cleanupReport.probe_removed = false; cleanupReport.probe_cleanup_error = error.message; }
}
report.cleanup = cleanupReport;
if (failure) report.status = 'failed';
else report.status = 'passed';
report.finished_at = new Date().toISOString();
try { await stageProgress('report_finalizing', { status: report.status, cleanup_verified: cleanupReport.cleanup_verified ?? null }); }
catch (error) { report.progress_write_error = error.message; }
await persistReport();
if (failure) throw failure;
process.stdout.write(`${JSON.stringify({ status: report.status, report: reportPath, checks: report.checks.length })}\n`);
