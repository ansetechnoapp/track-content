import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const directory = path.dirname(fileURLToPath(import.meta.url));
const source = path.join(directory, "baseline", "settings-light-mixed.png");
const output = path.join(directory, "proposals");
const width = 1920;
const height = 1028;

function luminance(r, g, b) {
  return r * 0.2126 + g * 0.7152 + b * 0.0722;
}

function isCyan(r, g, b) {
  return g > r * 1.22 && b > r * 1.18 && Math.abs(g - b) < 92;
}

function recolorLightShell(r, g, b) {
  const y = luminance(r, g, b);
  if (isCyan(r, g, b)) return y < 95 ? [217, 239, 243] : [14, 116, 144];
  const chroma = Math.max(r, g, b) - Math.min(r, g, b);
  if (chroma > 32) {
    if (y < 90) return [232, 238, 241];
    return [54, 91, 105];
  }
  if (y < 38) return [246, 247, 249];
  if (y < 78) return [228, 232, 236];
  if (y < 180) return [86, 96, 106];
  return [31, 35, 40];
}

function recolorDarkWorkspace(r, g, b) {
  const y = luminance(r, g, b);
  if (isCyan(r, g, b)) return y > 145 ? [21, 55, 60] : [8, 194, 205];
  const chroma = Math.max(r, g, b) - Math.min(r, g, b);
  if (chroma > 38) return [r, g, b];
  if (y > 250) return [27, 30, 34];
  if (y > 228) return [17, 19, 21];
  if (y > 190) return [54, 60, 67];
  if (y > 112) return [160, 169, 178];
  return [229, 233, 237];
}

async function render(name, recolorRegion) {
  const { data, info } = await sharp(source).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
  if (info.width !== width || info.height !== height || info.channels !== 4) {
    throw new Error(`Viewport inattendu : ${info.width} × ${info.height}, ${info.channels} canaux.`);
  }
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      if (!recolorRegion(x, y)) continue;
      const index = (y * width + x) * 4;
      const [r, g, b] = name === "light"
        ? recolorLightShell(data[index], data[index + 1], data[index + 2])
        : recolorDarkWorkspace(data[index], data[index + 1], data[index + 2]);
      data[index] = r;
      data[index + 1] = g;
      data[index + 2] = b;
    }
  }
  const destination = path.join(output, `settings-global-${name}.png`);
  await sharp(data, { raw: info }).png().toFile(destination);
  return destination;
}

// Les captures de base montrent déjà la zone de travail en clair et la rail
// persistante en sombre. On simule le changement des surfaces qui divergent.
const sidebarWidth = 272;
const titlebarHeight = 38;
const light = await render("light", (x, y) => x < sidebarWidth || y < titlebarHeight);
const dark = await render("dark", (x, y) => x >= sidebarWidth && y >= titlebarHeight);
process.stdout.write(`${JSON.stringify({ source, light, dark, viewport: `${width}x${height}` })}\n`);
