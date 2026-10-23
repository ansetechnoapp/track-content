import { build } from "esbuild";
import path from "node:path";
import { fileURLToPath } from "node:url";

const directory = path.dirname(fileURLToPath(import.meta.url));
await build({
  entryPoints: [path.join(directory, "pixi-entry.js")],
  outfile: path.join(directory, "..", "src", "editing_studio", "pixi-studio.bundle.js"),
  bundle: true,
  format: "iife",
  platform: "browser",
  target: ["chrome120"],
  minify: true,
  treeShaking: true,
  legalComments: "none",
});
