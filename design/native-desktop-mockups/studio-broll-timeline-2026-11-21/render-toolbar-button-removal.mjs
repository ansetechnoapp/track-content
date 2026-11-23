import sharp from 'sharp';

const [inputPath, outputPath] = process.argv.slice(2);
if (!inputPath || !outputPath) {
  throw new Error('Usage: node render-toolbar-button-removal.mjs <live-capture.png> <output.png>');
}

const metadata = await sharp(inputPath).metadata();
if (metadata.width !== 1920 || metadata.height !== 1028) {
  throw new Error(`Expected a 1920×1028 live capture; received ${metadata.width}×${metadata.height}.`);
}

const toolbarBackground = Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1028">
  <rect x="320" y="486" width="384" height="33" fill="#262626"/>
</svg>`);
const shiftedControls = await sharp(inputPath)
  .extract({ left: 384, top: 486, width: 382, height: 33 })
  .png()
  .toBuffer();

await sharp(inputPath)
  .composite([
    { input: toolbarBackground, left: 0, top: 0 },
    { input: shiftedControls, left: 322, top: 486 },
  ])
  .png()
  .toFile(outputPath);

console.log(`Mockup rendered: ${outputPath}`);
