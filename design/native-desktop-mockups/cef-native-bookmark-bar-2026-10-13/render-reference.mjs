import {readFile, writeFile} from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import sharp from 'sharp';

const folder = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(folder, '../../..');
const baseline = await readFile(path.join(root, 'work/gui-diagnostics/native-bookmark-preference-probe-2026-10-13/initial.png'));
const reference = await readFile(path.join(root, 'work/gui-diagnostics/native-bookmark-video-2026-10-13/frame-0005s.png'));
const image = bytes => `data:image/png;base64,${bytes.toString('base64')}`;
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="866">
  <defs><clipPath id="page"><rect x="987" y="398" width="600" height="468"/></clipPath><clipPath id="bar"><rect x="987" y="358" width="600" height="40"/></clipPath></defs>
  <image href="${image(baseline)}" width="1600" height="1000"/>
  <image href="${image(baseline)}" y="40" width="1600" height="1000" clip-path="url(#page)"/>
  <image href="${image(reference)}" x="987" y="358" width="1552" height="652" clip-path="url(#bar)"/>
</svg>`;
await writeFile(path.join(folder, 'native-bookmark-bar-target.svg'), svg);
await sharp(Buffer.from(svg)).png().toFile(path.join(folder, 'native-bookmark-bar-target.png'));
