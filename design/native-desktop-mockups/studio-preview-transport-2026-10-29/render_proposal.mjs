import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const ROOT = path.dirname(fileURLToPath(import.meta.url));
const CURRENT_CAPTURE = path.join(ROOT, 'user-current-capture.png');
const FRAME = await sharp(CURRENT_CAPTURE)
  .extract({ left: 119, top: 51, width: 204, height: 363 })
  .png()
  .toBuffer();
const TEMPLATE = await readFile(path.join(ROOT, 'proposal.svg'), 'utf8');
const SVG = TEMPLATE.replace('__CURRENT_FRAME_BASE64__', FRAME.toString('base64'));
await sharp(Buffer.from(SVG)).png().toFile(path.join(ROOT, 'preview-transport-proposal-592x408.png'));
