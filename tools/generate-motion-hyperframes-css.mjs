import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import postcss from "postcss";
import tailwindcss from "@tailwindcss/postcss";

const root = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const inputPath = path.join(root, "tools", "motion-hyperframes-tailwind.css");
const outputPath = path.join(root, "public", "demos", "motion-hyperframes", "tailwind.css");
const source = '@import "tailwindcss" source(none);\n@source "../app/domain/motion-hyperframes";\n@source "../app/domain/dynamic-text-hyperframes";\n@source "../app/domain/quiz-video-hyperframes";\n@source "../app/domain/motion-sequence-hyperframes";\n@source "../app/domain/vectorization-hyperframes";\n@source "../app/domain/mocap-stickman-hyperframes";\n@source "../app/domain/seekable-frame-hyperframes";\n@source "../app/domain/codex-training-hyperframes";\n@source "../app/domain/stickman-demo-hyperframes";\n@source "../app/domain/overlay-illustrations-hyperframes";\n';
const compiled = await postcss([tailwindcss()]).process(source, { from: inputPath, map: false });
await mkdir(path.dirname(outputPath), { recursive: true });
await writeFile(outputPath, compiled.css, "utf8");
process.stdout.write(`Tailwind HyperFrames compilé : ${path.relative(root, outputPath)} (${compiled.css.length} caractères)\n`);
