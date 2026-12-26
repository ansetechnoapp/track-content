// Build and publish one immutable Desktop + CEF runtime bundle.
import { access, copyFile, mkdir, readFile, readdir, rename, stat, writeFile } from 'node:fs/promises';
import { createReadStream } from 'node:fs';
import { createHash, randomUUID } from 'node:crypto';
import { execFile as execFileCallback } from 'node:child_process';
import { promisify } from 'node:util';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runLocalCommand } from '../../../tools/local-process.mjs';
import { getResourceSchedulerStatus, withResourceLease } from '../../../tools/resource-scheduler.mjs';
import { purgeOldBundles } from './agent-update-retention.mjs';
import { grantCefRuntimeSandboxReadAccess } from './cef-runtime-sandbox-acl.mjs';

const execFile = promisify(execFileCallback);
const root = fileURLToPath(new URL('../../../', import.meta.url));
const desktop = path.join(root, 'native/track-content-desktop');
const updatesRoot = path.resolve(desktop, 'target/agent-updates');
const cliArgs = process.argv.slice(2);
let runtimeDirectory;
for (let index = 0; index < cliArgs.length; index += 1) {
  const value = cliArgs[index];
  if (value === '--activate') continue;
  if (value === '--runtime-dir' && cliArgs[index + 1] && !cliArgs[index + 1].startsWith('--')) {
    if (runtimeDirectory) throw new Error('--runtime-dir ne peut être fourni qu’une fois.');
    runtimeDirectory = path.resolve(root, cliArgs[index + 1]);
    index += 1;
    continue;
  }
  throw new Error('Options : --activate, --runtime-dir <runtime CEF sous target/agent-updates>.');
}
if (runtimeDirectory && !runtimeDirectory.toLowerCase().startsWith(`${updatesRoot}${path.sep}`.toLowerCase())) {
  throw new Error('--runtime-dir doit rester sous native/track-content-desktop/target/agent-updates/.');
}
const protocolVersion = 5;
const cefRuntimeProtocolVersion = 12;
const runtimeStorageFormat = 'copy-isolated-lpac-read-v1';

async function sha256(file) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest('hex');
}

async function validateRuntime(directory, requireCodecBuild = false) {
  let manifest;
  try {
    manifest = JSON.parse(await readFile(path.join(directory, 'runtime.json'), 'utf8'));
  } catch (error) {
    throw new Error(`Runtime CEF absent ou illisible dans ${directory} : ${error.message}`);
  }
  if (manifest.schema_version !== 2 || manifest.protocol_version !== cefRuntimeProtocolVersion
      || manifest.cef !== '154.0.34' || manifest.chromium !== '154.0.8037.98'
      || manifest.architecture !== 'x64' || manifest.sandbox !== 'cef_bootstrap') {
    throw new Error(`Runtime CEF incompatible dans ${directory}; protocole ${cefRuntimeProtocolVersion} et manifeste schema 2 requis.`);
  }
  if (requireCodecBuild && (manifest.proprietary_codecs !== true || manifest.ffmpeg_branding !== 'Chrome'
      || !String(manifest.cef_distribution || '').startsWith('cef_binary_154.0.34+g14c5a08+chromium-154.0.8037.98_windows64_minimal'))) {
    throw new Error(`Runtime CEF sans preuve d’un build minimal 154.0.34 avec proprietary_codecs=true et ffmpeg_branding=Chrome : ${directory}.`);
  }
  for (const name of ['track-content-browser.exe', 'track-content-browser.dll', 'libcef.dll']) {
    const expected = manifest.files?.[name];
    if (typeof expected !== 'string' || !/^[0-9a-f]{64}$/i.test(expected)) {
      throw new Error(`Empreinte ${name} absente du runtime.json.`);
    }
    if (await sha256(path.join(directory, name)) !== expected.toLowerCase()) {
      throw new Error(`Empreinte CEF incorrecte pour ${name} dans ${directory}.`);
    }
  }
  for (const name of ['icudtl.dat', 'resources.pak', 'locales/en-US.pak']) {
    await access(path.join(directory, name));
  }
  return { directory, manifest, manifestSha256: await sha256(path.join(directory, 'runtime.json')) };
}

async function chooseRuntime() {
  const candidates = [
    path.join(desktop, 'runtime/cef/154.0.34-codecs'),
    path.join(desktop, 'runtime/cef/154.0.34'),
    path.join(desktop, 'target/debug/runtime/cef/154.0.34'),
  ];
  let lastError;
  for (const candidate of candidates) {
    try { return await validateRuntime(candidate, true); }
    catch (error) { lastError = error; }
  }
  throw lastError || new Error('Runtime CEF 154 avec H.264/AAC absent.');
}

async function publishTree(source, destination) {
  await mkdir(destination, { recursive: true });
  for (const entry of await readdir(source, { withFileTypes: true })) {
    const from = path.join(source, entry.name);
    const to = path.join(destination, entry.name);
    if (entry.isDirectory()) {
      await publishTree(from, to);
      continue;
    }
    if (!entry.isFile()) continue;
    try {
      const current = await stat(to);
      const original = await stat(from);
      if (current.size === original.size && await sha256(to) === await sha256(from)) continue;
      throw new Error(`Le bundle immuable contient déjà un fichier CEF différent : ${to}`);
    } catch (error) {
      if (error.code !== 'ENOENT') throw error;
    }
    // Do not hard-link here: browser-runtime/build.mjs replaces files in its
    // development output in place. A hard link would let that later build
    // mutate an already-published, supposedly immutable runtime bundle.
    try { await copyFile(from, to, 1); }
    catch (error) {
      if (error.code === 'EEXIST') {
        if (await sha256(from) === await sha256(to)) continue;
        throw new Error(`Conflit de publication du runtime : ${to}`);
      }
      throw error;
    }
  }
}

const runtime = runtimeDirectory ? await validateRuntime(runtimeDirectory, true) : await chooseRuntime();
const args = ['build', '--locked', '--offline', '--manifest-path', path.join(desktop, 'Cargo.toml'), '--bin', 'track-content-desktop-agent-update'];
// Cargo uses every core, or the TRACK_RESOURCE_CPU_THREADS cap. The lease leaves one core
// unreserved: light tasks can still start, and a long-lived one cannot hold the build back.
const { limits } = await getResourceSchedulerStatus();
const resources = {
  memoryMiB: 4096,
  cpuThreads: Math.max(1, limits.cpuThreads - 1),
  locks: ['cargo-target:native-track-content-desktop'],
};
await withResourceLease(resources, async () => {
  const result = await runLocalCommand('cargo', args, {
    cwd: root,
    resources,
    additionalEnv: { CARGO_BUILD_JOBS: String(limits.cpuThreads) },
    timeoutMs: 30 * 60 * 1000,
    maxStdoutBytes: 2 * 1024 * 1024,
  });
  process.stderr.write(result.stderr);
  if (result.code !== 0) {
    process.exitCode = result.code;
    return;
  }

  const built = path.join(desktop, 'target/debug/track-content-desktop-agent-update.exe');
  const executableHash = await sha256(built);
  const bundleId = createHash('sha256')
    .update(executableHash)
    .update('\n')
    .update(runtime.manifestSha256)
    .update('\n')
    .update(runtimeStorageFormat)
    .digest('hex');
  const updates = updatesRoot;
  const version = path.join(updates, bundleId);
  const executable = path.join(version, 'track-content-desktop.exe');
  const runtimeDestination = path.join(version, 'runtime/cef/154.0.34');
  await mkdir(version, { recursive: true });
  try { await copyFile(built, executable, 1); }
  catch (error) {
    if (error.code !== 'EEXIST' || await sha256(executable) !== executableHash) throw error;
  }
  if (await sha256(executable) !== executableHash) throw new Error('Le binaire publié ne correspond pas au binaire compilé.');
  await publishTree(runtime.directory, runtimeDestination);
  const sandboxAcl = await grantCefRuntimeSandboxReadAccess(runtimeDestination);
  const bundledRuntime = await validateRuntime(runtimeDestination);
  if (bundledRuntime.manifestSha256 !== runtime.manifestSha256) throw new Error('Le runtime copié ne correspond plus au runtime validé.');

  const bundle = {
    schema_version: 1,
    protocol_version: protocolVersion,
    runtime_storage: runtimeStorageFormat,
    runtime_sandbox_acl: { sid: sandboxAcl.sid, access: sandboxAcl.access },
    bundle_id: bundleId,
    executable: { name: path.basename(executable), sha256: executableHash, bytes: (await stat(executable)).size },
    runtime: { path: 'runtime/cef/154.0.34/runtime.json', sha256: bundledRuntime.manifestSha256 },
    development_distribution_root: root,
  };
  const bundlePath = path.join(version, 'bundle.json');
  const bundleBytes = JSON.stringify(bundle, null, 2) + '\n';
  try {
    const prior = await readFile(bundlePath, 'utf8');
    if (prior !== bundleBytes) throw new Error(`Manifeste de bundle immuable différent : ${bundlePath}`);
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
    await writeFile(bundlePath, bundleBytes, { flag: 'wx' });
  }
  const bundleHash = await sha256(bundlePath);
  const record = {
    schema_version: 2,
    protocol_version: protocolVersion,
    bundle_id: bundleId,
    executable,
    sha256: executableHash,
    bytes: (await stat(executable)).size,
    bundle_manifest: bundlePath,
    bundle_manifest_sha256: bundleHash,
    runtime_manifest: path.join(runtimeDestination, 'runtime.json'),
    runtime_manifest_sha256: bundledRuntime.manifestSha256,
    built_at: new Date().toISOString(),
    restart_required_to_load_new_code: true,
    source_tree: root,
  };

  await mkdir(updates, { recursive: true });
  const temporary = path.join(updates, `${randomUUID()}.json`);
  await writeFile(temporary, JSON.stringify(record, null, 2), { flag: 'wx' });
  await rename(temporary, path.join(updates, 'latest.json'));

  if (process.argv.includes('--activate')) {
    if (process.platform !== 'win32' || !process.env.APPDATA) {
      throw new Error('--activate requiert le profil Windows utilisateur APPDATA.');
    }
    const shortcut = path.join(process.env.APPDATA, 'Microsoft/Windows/Start Menu/Programs/Track Content Desktop.lnk');
    const script = fileURLToPath(new URL('./Activate-DesktopShortcut.ps1', import.meta.url));
    await execFile('powershell.exe', [
      '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', script,
      '-ShortcutPath', shortcut, '-TargetPath', executable, '-WorkingDirectory', root,
    ], { windowsHide: true, timeout: 30_000 });
    record.shortcut = shortcut;
    record.shortcut_activation = 'activated';
  }

  // The new bundle is already live: a failed purge is reported, never fatal.
  record.retention = await purgeOldBundles({ updatesRoot: updates })
    .catch((error) => ({ skipped: error.message }));
  process.stdout.write(`${JSON.stringify(record)}\n`);
}, {
  onWaiting: () => process.stderr.write('En attente du budget RAM/CPU et du verrou Cargo du scheduler partagé…\n'),
});
