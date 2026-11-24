import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repositoryRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const manifestPath = path.join(repositoryRoot, 'native', 'track-content-desktop', 'Cargo.toml');
const debugBinary = path.join(
  repositoryRoot,
  'native',
  'track-content-desktop',
  'target',
  'debug',
  process.platform === 'win32' ? 'track-content-desktop.exe' : 'track-content-desktop'
);

const forwardedArgs = process.argv.slice(2);
if (forwardedArgs[0] === '--') forwardedArgs.shift();

let result;
if (fs.existsSync(debugBinary)) {
  result = spawnSync(
    debugBinary,
    ['--project-artifacts-cli', ...forwardedArgs],
    { cwd: repositoryRoot, stdio: 'inherit' }
  );
} else {
  result = spawnSync(
    process.platform === 'win32' ? 'cargo.exe' : 'cargo',
    [
      'run',
      '--quiet',
      '--manifest-path',
      manifestPath,
      '--bin',
      'track-content-desktop',
      '--',
      '--project-artifacts-cli',
      ...forwardedArgs,
    ],
    { cwd: repositoryRoot, stdio: 'inherit' }
  );
}

if (result.error) {
  console.error(`Impossible d'exécuter la commande : ${result.error.message}`);
  process.exitCode = 1;
} else {
  process.exitCode = result.status ?? 1;
}
