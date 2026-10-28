import sharp from 'sharp';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const folder = path.dirname(fileURLToPath(import.meta.url));
await sharp(path.join(folder, 'capture-user-1278x799.png'))
  .composite([{ input: path.join(folder, 'proposal-initial-with-projets.svg'), left: 0, top: 0 }])
  .png()
  .toFile(path.join(folder, 'proposal-initial-with-projets.png'));
