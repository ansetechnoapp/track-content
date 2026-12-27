import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import postcss from "postcss";
import tailwindcss from "@tailwindcss/postcss";
import { demosDirectory } from "./desktop-root.mjs";

const root = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const inputPath = path.join(root, "tools", "motion-hyperframes-tailwind.css");
const outputPath = path.join(demosDirectory(root), "motion-hyperframes", "tailwind.css");
const source = '@import "tailwindcss" source(none);\n@source "../backend/domain/motion-hyperframes";\n@source "../backend/domain/dynamic-text-hyperframes";\n@source "../backend/domain/motion-sequence-hyperframes";\n@source "../backend/domain/vectorization-hyperframes";\n@source "../backend/domain/seekable-frame-hyperframes";\n@source "../backend/domain/codex-training-hyperframes";\n@source "../backend/domain/overlay-illustrations-hyperframes";\n';
const compiled = await postcss([tailwindcss()]).process(source, { from: inputPath, map: false });
await mkdir(path.dirname(outputPath), { recursive: true });
await writeFile(outputPath, compiled.css, "utf8");
process.stdout.write(`Tailwind HyperFrames compilé : ${path.relative(root, outputPath)} (${compiled.css.length} caractères)\n`);
