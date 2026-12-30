// Build the public CEF component inside the existing repository and shared lease.
import {execFileSync} from 'node:child_process';
import {access, copyFile, link, mkdir, readdir, readFile, rename, stat, unlink, writeFile} from 'node:fs/promises';
import {createReadStream} from 'node:fs';
import {createHash, randomUUID} from 'node:crypto';
import os from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {runLocalCommand} from '../../../tools/local-process.mjs';

const component = path.dirname(fileURLToPath(import.meta.url));
const desktop = path.dirname(component);
const workspace = path.resolve(desktop, '../..');
const runtime = path.join(desktop, 'runtime/cef');
const defaultOutput = path.join(runtime, '154.0.34');
let output = defaultOutput;
const protocolSource = await readFile(path.join(component, 'src/protocol.rs'), 'utf8');
const protocolMatch = protocolSource.match(/pub const PROTOCOL_VERSION: u32 = (\d+);/);
if (!protocolMatch) throw new Error('Version de protocole absente de browser-runtime/src/protocol.rs.');
const protocolVersion = Number(protocolMatch[1]);
// MSVC cannot emit a few long CEF wrapper object names in a deeply nested target.
// This is only a generated Cargo cache inside the existing repository.
let cargoTarget = path.join(workspace, '.tmp/cef');
const workspaceTmpRoot = path.resolve(workspace, '.tmp');
const durableCodecSdk = path.join(desktop, 'runtime/cef-codecs-sdk');
const codecSdkRoots = [workspaceTmpRoot + path.sep, path.resolve('T:/build') + path.sep, durableCodecSdk + path.sep].map(value => value.toLowerCase());
const temporaryCargoRoots = [workspaceTmpRoot, path.resolve('T:/')];
const isInside = (candidate, roots) => roots.some(root => {
  const relative = path.relative(root, candidate);
  return relative !== '' && relative !== '..' && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative);
});

// Garde-fou préventif Windows MAX_PATH (260 car.) pour éviter les échecs C1083 de cef-dll-sys.
const MAX_SAFE_CARGO_TARGET_LEN = 95;
const MAX_SAFE_CEF_SDK_LEN = 155;
function detectWindowsLongPathsEnabled() {
  if (process.platform !== 'win32') return true;
  try {
    const out = execFileSync(
      'reg',
      ['query', 'HKLM\\SYSTEM\\CurrentControlSet\\Control\\FileSystem', '/v', 'LongPathsEnabled'],
      {encoding: 'utf8', timeout: 3000, stdio: ['ignore', 'pipe', 'ignore']},
    );
    return /LongPathsEnabled\s+REG_DWORD\s+0x1\b/i.test(out);
  } catch {
    return false;
  }
}

const args = process.argv.slice(2);
const incremental = args.includes('--incremental');
let customCefPath;
let customCargoTarget = false;
for (let index = 0; index < args.length; index += 1) {
  if (args[index] === '--incremental') continue;
  if (args[index] === '--output-dir') {
    if (!args[index + 1] || args[index + 1].startsWith('--')) throw new Error('--output-dir attend un dossier.');
    if (output !== defaultOutput) throw new Error('--output-dir ne peut être fourni qu’une fois.');
    output = path.resolve(args[index + 1]);
    index += 1;
    continue;
  }
  if (args[index] === '--cef-sdk-dir') {
    if (customCefPath || !args[index + 1] || args[index + 1].startsWith('--')) throw new Error('--cef-sdk-dir attend un seul dossier SDK.');
    customCefPath = path.resolve(args[index + 1]);
    index += 1;
    continue;
  }
  if (args[index] === '--cargo-target-dir') {
    if (!args[index + 1] || args[index + 1].startsWith('--') || customCargoTarget) {
      throw new Error('--cargo-target-dir attend un dossier temporaire unique.');
    }
    cargoTarget = path.resolve(args[index + 1]);
    customCargoTarget = true;
    index += 1;
    continue;
  }
  throw new Error('Options : --incremental, --output-dir <dossier sous target/agent-updates>, --cef-sdk-dir <SDK CEF codecs conserve>, --cargo-target-dir <cache sous .tmp ou T:/>.');
}
const agentUpdates = path.resolve(desktop, 'target/agent-updates') + path.sep;
if (output !== defaultOutput && !output.startsWith(agentUpdates)) {
  throw new Error('--output-dir doit rester sous target/agent-updates/.');
}
if (customCargoTarget && !isInside(cargoTarget, temporaryCargoRoots)) {
  throw new Error('--cargo-target-dir doit rester sous .tmp/ ou T:/.');
}
if (!customCefPath) customCefPath = path.join(durableCodecSdk, 'cef_binary_154.0.34+g14c5a08+chromium-154.0.8037.98_windows64_minimal');
if (process.platform !== 'win32') throw new Error('Ce composant cible Windows x64.');
if (process.arch !== 'x64') throw new Error('Runtime CEF x64 requis.');

const longPathsEnabled = detectWindowsLongPathsEnabled();
if (!longPathsEnabled) {
  if (cargoTarget.length > MAX_SAFE_CARGO_TARGET_LEN) {
    throw new Error(
      `Garde-fou MAX_PATH : --cargo-target-dir (${cargoTarget.length} car. > ${MAX_SAFE_CARGO_TARGET_LEN}) risque fatal error C1083 dans cef-dll-sys sans LongPathsEnabled. Utilise un chemin court sous .tmp/ ou T:/, ou active LongPathsEnabled.`,
    );
  }
  if (customCefPath && customCefPath.length > MAX_SAFE_CEF_SDK_LEN) {
    console.warn(
      `[MAX_PATH] Chemin SDK CEF long (${customCefPath.length} car., LongPathsEnabled=0) : ${customCefPath}. En cas d'erreur MSVC C1083, passe --cef-sdk-dir vers un chemin plus court ou active LongPathsEnabled.`,
    );
  }
}

const cmakeRoot = 'C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/Common7/IDE/CommonExtensions/Microsoft/CMake';
await Promise.all([
  access(path.join(cmakeRoot,'CMake/bin/cmake.exe')),
  access(path.join(cmakeRoot,'Ninja/ninja.exe')),
  access(path.join(workspace, 'tools/resource-scheduler.mjs')),
]);
const startedAt = new Date().toISOString();
console.log(`Compilation CEF démarrée ${startedAt} (LongPathsEnabled=${longPathsEnabled ? 1 : 0}, targetLen=${cargoTarget.length})`);
let cefPath;
try {
  for (const item of await readdir(path.join(runtime,'build/release/build'),{withFileTypes:true})) {
    if(!item.isDirectory() || !item.name.startsWith('cef-dll-sys-')) continue;
    const candidate=path.join(runtime,'build/release/build',item.name,'out/cef_windows_x86_64');
    try { await access(path.join(candidate,'archive.json')); cefPath=candidate; break; } catch {}
  }
} catch (error) { if(error.code !== 'ENOENT') throw error; }
let codecArchiveName;
if (customCefPath) {
  if (!codecSdkRoots.some(root => customCefPath.toLowerCase().startsWith(root))) {
    throw new Error('--cef-sdk-dir doit rester dans le SDK codecs conservé, sous .tmp/ ou sous T:/build/.');
  }
  const archive = JSON.parse(await readFile(path.join(customCefPath, 'archive.json'), 'utf8'));
  codecArchiveName = archive.name;
  const expectedArchive = 'cef_binary_154.0.34+g14c5a08+chromium-154.0.8037.98_windows64_minimal';
  if (archive.type !== 'minimal' || typeof codecArchiveName !== 'string' || !codecArchiveName.startsWith(expectedArchive)) {
    throw new Error(`SDK CEF compilé incompatible : ${JSON.stringify(archive)}.`);
  }
  await Promise.all([
    access(path.join(customCefPath, 'include/cef_version.h')),
    access(path.join(customCefPath, 'Release/libcef.lib')),
    access(path.join(customCefPath, 'Release/libcef.dll')),
  ]);
  // make_distrib.py keeps binaries in Release/ and resources in Resources/.
  // cef-dll-sys expects the local CEF_PATH to have both sets at its root.
  for (const subdirectory of ['Release', 'Resources']) {
    for (const item of await readdir(path.join(customCefPath, subdirectory), { withFileTypes: true })) {
      if (item.isDirectory() && item.name === 'locales') {
        const locales = path.join(customCefPath, 'locales');
        await mkdir(locales, { recursive: true });
        for (const locale of await readdir(path.join(customCefPath, subdirectory, item.name), { withFileTypes: true })) {
          if (locale.isFile()) await copyFile(path.join(customCefPath, subdirectory, item.name, locale.name), path.join(locales, locale.name));
        }
      } else if (item.isFile()) {
        await copyFile(path.join(customCefPath, subdirectory, item.name), path.join(customCefPath, item.name));
      }
    }
  }
  const argsGn = await readFile(customCefPath.toLowerCase().startsWith((durableCodecSdk + path.sep).toLowerCase())
    ? path.join(customCefPath, 'codec-build-args.gn')
    : 'T:/build/chromium/src/out/Release_GN_x64/args.gn', 'utf8');
  if (!/\bproprietary_codecs\s*=\s*true\b/.test(argsGn) || !/\bffmpeg_branding\s*=\s*"Chrome"/.test(argsGn)) {
    throw new Error('Les args.gn du build CEF ne confirment pas H.264/AAC avec ffmpeg_branding="Chrome".');
  }
  cefPath = customCefPath;
}
if (incremental) {
  if (!cefPath) throw new Error('SDK CEF déjà préparé requis pour --incremental.');
  await access(path.join(cargoTarget, 'release/track_content_browser.dll'));
}
if (!cefPath) {
  const sdk = await fetch('https://cef-builds.spotifycdn.com/cef_binary_154.0.34%2Bg14c5a08%2Bchromium-154.0.8037.98_windows64_minimal.tar.bz2', {method:'HEAD',signal:AbortSignal.timeout(30000)});
  if (!sdk.ok) throw new Error(`SDK CEF indisponible (${sdk.status}); compilation annulée.`);
}
const buildResources = {profile:'cef-browser-build',memoryMiB:incremental ? 1536 : 4096,cpuThreads:os.availableParallelism(),locks:['cargo-target:native-track-content-desktop','native:cef-window-check']};
const result = await runLocalCommand('cargo', ['build','--release','--locked',...(incremental ? ['--offline'] : []),'--manifest-path',path.join(component,'Cargo.toml'),'--target-dir',cargoTarget], {
  cwd: workspace,
  resources: buildResources,
  additionalEnv:{CARGO_BUILD_JOBS:String(buildResources.cpuThreads),CMAKE_BUILD_PARALLEL_LEVEL:String(buildResources.cpuThreads),...(cefPath ? {CEF_PATH:cefPath} : {}),PATH:`${cmakeRoot}/CMake/bin;${cmakeRoot}/Ninja;${process.env.PATH ?? process.env.Path}`},
  timeoutMs: 1200000, waitTimeoutMs: 1800000,
});
console.log(result.stdout+result.stderr);
if (result.code !== 0) { process.exitCode=result.code; } else {
  const release = path.join(cargoTarget, 'release');
  for (const name of ['bootstrap.exe','track_content_browser.dll','libcef.dll','icudtl.dat','resources.pak']) await access(path.join(release,name));
  if (!cefPath) {
    for (const item of await readdir(path.join(release,'build'),{withFileTypes:true})) {
      if(!item.isDirectory() || !item.name.startsWith('cef-dll-sys-')) continue;
      const candidate=path.join(release,'build',item.name,'out/cef_windows_x86_64');
      try { await access(path.join(candidate,'CREDITS.html')); cefPath=candidate; break; } catch {}
    }
  }
  if (!cefPath) throw new Error('Le fichier CREDITS.html du SDK CEF est absent.');
  await mkdir(output,{recursive:true});
  const digest = async file => {
    const hash = createHash('sha256');
    for await (const bytes of createReadStream(file)) hash.update(bytes);
    return hash.digest('hex');
  };
  const install = async (source, destination) => {
    const destinationMatches = async () => {
      try {
        return (await stat(source)).size === (await stat(destination)).size
          && await digest(source) === await digest(destination);
      } catch (error) { if (error.code !== 'ENOENT') throw error; }
      return false;
    };
    if (incremental && await destinationMatches()) return;

    // Published version directories are immutable. For the development runtime,
    // stage beside the destination and atomically replace its directory entry:
    // older published bundles may still hard-link the previous file identity.
    const temporary = path.join(path.dirname(destination), `.${path.basename(destination)}.${process.pid}.${randomUUID()}.tmp`);
    await copyFile(source, temporary, 1);
    if (output !== defaultOutput) {
      try {
        await link(temporary, destination);
      } catch (error) {
        if (error.code === 'EEXIST' && await destinationMatches()) return;
        throw error;
      } finally {
        await unlink(temporary).catch(() => {});
      }
      return;
    }
    try {
      await rename(temporary, destination);
    } catch (error) {
      await unlink(temporary).catch(() => {});
      throw error;
    }
  };
  // A loaded DLL cannot be overwritten: report the error without killing an app.
  for (const item of await readdir(release,{withFileTypes:true})) {
    if (item.isFile() && /\.(dll|pak|dat|bin|txt|json)$/.test(item.name) && !item.name.startsWith('track_content_browser')) {
      await install(path.join(release,item.name),path.join(output,item.name));
    }
  }
  await mkdir(path.join(output,'locales'),{recursive:true});
  for (const item of await readdir(path.join(release,'locales'),{withFileTypes:true})) {
    if(item.isFile()) await install(path.join(release,'locales',item.name),path.join(output,'locales',item.name));
  }
  await install(path.join(release,'track_content_browser.dll'),path.join(output,'track-content-browser.dll'));
  await install(path.join(release,'bootstrap.exe'),path.join(output,'track-content-browser.exe'));
  await install(path.join(cefPath,'CREDITS.html'),path.join(output,'CREDITS.html'));
  const sha256 = async name => createHash('sha256').update(await readFile(path.join(output,name))).digest('hex');
  const manifest={schema_version:2,protocol_version:protocolVersion,offscreen_renderer:true,offscreen_capture:true,cef:'154.0.34',chromium:'154.0.8037.98',architecture:'x64',sandbox:'cef_bootstrap',source:customCefPath?'https://github.com/chromiumembedded/cef':'https://github.com/tauri-apps/cef-rs',...(customCefPath?{proprietary_codecs:true,ffmpeg_branding:'Chrome',cef_distribution:codecArchiveName}:{}),startedAt,completedAt:new Date().toISOString(),files:{}};
  for (const name of ['track-content-browser.exe','track-content-browser.dll','libcef.dll']) manifest.files[name]=await sha256(name);
  await writeFile(path.join(output,'runtime.json'),JSON.stringify(manifest,null,2)+'\n');
  console.log(`Runtime installé : ${output}`);
}
