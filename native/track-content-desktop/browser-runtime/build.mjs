// Build the public CEF component inside the existing repository and shared lease.
import {access, copyFile, mkdir, readdir, readFile, stat, writeFile} from 'node:fs/promises';
import {createReadStream} from 'node:fs';
import {createHash} from 'node:crypto';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {runLocalCommand} from '../../../tools/local-process.mjs';

const component = path.dirname(fileURLToPath(import.meta.url));
const desktop = path.dirname(component);
const workspace = path.resolve(desktop, '../..');
const runtime = path.join(desktop, 'runtime/cef');
const defaultOutput = path.join(runtime, '154.0.34');
let output = defaultOutput;
// MSVC cannot emit a few long CEF wrapper object names in a deeply nested target.
// This is only a generated Cargo cache inside the existing repository.
const target = path.join(workspace, '.tmp/cef');
const args = process.argv.slice(2);
const incremental = args.includes('--incremental');
for (let index = 0; index < args.length; index += 1) {
  if (args[index] === '--incremental') continue;
  if (args[index] !== '--output-dir' || !args[index + 1] || args[index + 1].startsWith('--')) {
    throw new Error('Options : --incremental, --output-dir <dossier sous target/agent-updates>.');
  }
  if (output !== defaultOutput) throw new Error('--output-dir ne peut être fourni qu’une fois.');
  output = path.resolve(args[index + 1]);
  index += 1;
}
const agentUpdates = path.resolve(desktop, 'target/agent-updates') + path.sep;
if (output !== defaultOutput && !output.startsWith(agentUpdates)) {
  throw new Error('--output-dir doit rester sous target/agent-updates/.');
}
if (process.platform !== 'win32') throw new Error('Ce composant cible Windows x64.');
if (process.arch !== 'x64') throw new Error('Runtime CEF x64 requis.');
const cmakeRoot = 'C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/Common7/IDE/CommonExtensions/Microsoft/CMake';
await Promise.all([
  access(path.join(cmakeRoot,'CMake/bin/cmake.exe')),
  access(path.join(cmakeRoot,'Ninja/ninja.exe')),
  access(path.join(workspace, 'tools/resource-scheduler.mjs')),
]);
const startedAt = new Date().toISOString();
console.log(`Compilation CEF démarrée ${startedAt}`);
let cefPath;
try {
  for (const item of await readdir(path.join(runtime,'build/release/build'),{withFileTypes:true})) {
    if(!item.isDirectory() || !item.name.startsWith('cef-dll-sys-')) continue;
    const candidate=path.join(runtime,'build/release/build',item.name,'out/cef_windows_x86_64');
    try { await access(path.join(candidate,'archive.json')); cefPath=candidate; break; } catch {}
  }
} catch (error) { if(error.code !== 'ENOENT') throw error; }
if (incremental) {
  if (!cefPath) throw new Error('SDK CEF déjà préparé requis pour --incremental.');
  await access(path.join(target, 'release/track_content_browser.dll'));
}
if (!cefPath) {
  const sdk = await fetch('https://cef-builds.spotifycdn.com/cef_binary_154.0.34%2Bg14c5a08%2Bchromium-154.0.8037.98_windows64_minimal.tar.bz2', {method:'HEAD',signal:AbortSignal.timeout(30000)});
  if (!sdk.ok) throw new Error(`SDK CEF indisponible (${sdk.status}); compilation annulée.`);
}
const buildResources = {profile:'cef-browser-build',memoryMiB:incremental ? 1536 : 4096,cpuThreads:incremental ? 1 : 2,locks:['cargo-target:native-track-content-desktop','native:cef-window-check']};
const result = await runLocalCommand('cargo', ['build','--release','--locked',...(incremental ? ['--offline'] : []),'--manifest-path',path.join(component,'Cargo.toml'),'--target-dir',target], {
  cwd: workspace,
  resources: buildResources,
  additionalEnv:{CARGO_BUILD_JOBS:String(buildResources.cpuThreads),CMAKE_BUILD_PARALLEL_LEVEL:String(buildResources.cpuThreads),...(cefPath ? {CEF_PATH:cefPath} : {}),PATH:`${cmakeRoot}/CMake/bin;${cmakeRoot}/Ninja;${process.env.PATH ?? process.env.Path}`},
  timeoutMs: 1200000, waitTimeoutMs: 1800000,
});
console.log(result.stdout+result.stderr);
if (result.code !== 0) { process.exitCode=result.code; } else {
  const release = path.join(target, 'release');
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
    if (incremental) {
      try {
        if ((await stat(source)).size === (await stat(destination)).size
            && await digest(source) === await digest(destination)) return;
      } catch (error) { if (error.code !== 'ENOENT') throw error; }
    }
    await copyFile(source, destination);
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
  const manifest={schema_version:1,cef:'154.0.34',chromium:'154.0.8037.98',architecture:'x64',sandbox:'cef_bootstrap',source:'https://github.com/tauri-apps/cef-rs',startedAt,completedAt:new Date().toISOString(),files:{}};
  for (const name of ['track-content-browser.exe','track-content-browser.dll','libcef.dll']) manifest.files[name]=await sha256(name);
  await writeFile(path.join(output,'runtime.json'),JSON.stringify(manifest,null,2)+'\n');
  console.log(`Runtime installé : ${output}`);
}
