import sharp from 'sharp';

const [inputPath, outputPath] = process.argv.slice(2);
if (!inputPath || !outputPath) {
  throw new Error('Usage: node render-source-button-removal.mjs <live-capture.png> <output.png>');
}

const metadata = await sharp(inputPath).metadata();
if (metadata.width !== 1920 || metadata.height !== 1028) {
  throw new Error(`Expected a 1920×1028 live capture; received ${metadata.width}×${metadata.height}.`);
}

const overlay = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1028">
  <rect x="280" y="123" width="434" height="36" fill="#262626"/>
  <rect x="287" y="129" width="423" height="24" rx="4" fill="#202020" stroke="#484848" stroke-width="1"/>
  <text x="298" y="145" fill="#929292" font-family="Segoe UI, sans-serif" font-size="12">Rechercher…</text>
</svg>`);

await sharp(inputPath)
  .composite([{ input: overlay, left: 0, top: 0 }])
  .png()
  .toFile(outputPath);

console.log(`Mockup rendered: ${outputPath}`);
