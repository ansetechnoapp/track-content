const fs = require("node:fs/promises");
const path = require("node:path");
const sharp = require("sharp");

const directory = __dirname;
const baselinePath = path.join(directory, "baseline", "text-audio-1920x1028.png");
const outputPath = path.join(directory, "proposal-text-audio-zoom.png");

async function render() {
  const baseline = await sharp(baselinePath).metadata();
  if (baseline.width !== 1920 || baseline.height !== 1028) {
    throw new Error(`Capture de référence inattendue: ${baseline.width}x${baseline.height}`);
  }

  const overlay = Buffer.from(`
    <svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1028">
      <g transform="translate(-42 0)">
      <rect x="1562" y="692" width="270" height="30" rx="5" fill="#202124"/>
      <rect x="1570" y="696" width="22" height="22" rx="4" fill="#2a2b2e" stroke="#45464a"/>
      <text x="1577" y="712" fill="#dedee0" font-family="Segoe UI, Arial, sans-serif" font-size="14">−</text>
      <rect x="1598" y="696" width="22" height="22" rx="4" fill="#2a2b2e" stroke="#45464a"/>
      <text x="1605" y="712" fill="#dedee0" font-family="Segoe UI, Arial, sans-serif" font-size="14">+</text>
      <rect x="1628" y="706" width="78" height="4" rx="2" fill="#505256"/>
      <rect x="1628" y="706" width="28" height="4" rx="2" fill="#20bac7"/>
      <circle cx="1656" cy="708" r="6" fill="#d6d6d8" stroke="#202124" stroke-width="2"/>
      <rect x="1718" y="696" width="106" height="22" rx="4" fill="#252629" stroke="#45464a"/>
      <text x="1732" y="711" fill="#88898d" font-family="Segoe UI, Arial, sans-serif" font-size="11">Tout ajuster</text>
      </g>
    </svg>
  `);

  await sharp(baselinePath)
    .composite([{ input: overlay }])
    .png()
    .toFile(outputPath);
  process.stdout.write(`${outputPath}\n`);
}

render().catch((error) => {
  process.stderr.write(`${error.stack || error}\n`);
  process.exitCode = 1;
});
