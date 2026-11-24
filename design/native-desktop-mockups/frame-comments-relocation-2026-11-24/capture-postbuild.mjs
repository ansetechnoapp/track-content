import { spawn } from "node:child_process";
import { existsSync, mkdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  registerResourceProcess,
  resourceLeaseEnvironment,
  withResourceLease,
} from "../../../tools/resource-scheduler.mjs";

const evidenceDirectory = path.dirname(fileURLToPath(import.meta.url));
const repositoryRoot = path.resolve(evidenceDirectory, "../../..");
const executable = process.env.TRACK_FRAME_COMMENTS_EXECUTABLE
  ? path.resolve(process.env.TRACK_FRAME_COMMENTS_EXECUTABLE)
  : path.join(
      repositoryRoot,
      "native/track-content-desktop/target/debug/track-content-desktop.exe",
    );
const harness = path.join(
  repositoryRoot,
  "native/track-content-desktop/packaging/test-gui-snapshots.mjs",
);
const outputRoot = process.env.TRACK_FRAME_COMMENTS_OUTPUT_ROOT
  ? path.resolve(evidenceDirectory, process.env.TRACK_FRAME_COMMENTS_OUTPUT_ROOT)
  : path.join(evidenceDirectory, "implementation-captures-final-cue");
const outputRelativePath = path.relative(evidenceDirectory, outputRoot);
if (
  !outputRelativePath
  || outputRelativePath === ".."
  || outputRelativePath.startsWith(".." + path.sep)
  || path.isAbsolute(outputRelativePath)
) {
  throw new Error("Le dossier de sortie doit rester dans le dossier de preuves.");
}
const projectTitle = "L\u0027énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile";
const jobs = [
  ["wide-1920x1028", "1920x1028"],
  ["boundary-1280x820", "1280x820"],
  ["compact-980x680", "980x680"],
];

if (!existsSync(executable)) throw new Error(`Binaire diagnostique absent : ${executable}`);
if (!existsSync(harness)) throw new Error(`Harnais de capture absent : ${harness}`);
mkdirSync(outputRoot, { recursive: true });

await withResourceLease(
  {
    profile: "diagnostics",
    memoryMiB: 1024,
    cpuThreads: 1,
    locks: ["native-gui-diagnostic", "native:editing-studio-media"],
  },
  async () => {
    for (const [folder, size] of jobs) {
      const outputDirectory = path.join(outputRoot, folder);
      if (existsSync(outputDirectory)) {
        throw new Error(`Le dossier de sortie doit être absent avant la capture : ${outputDirectory}`);
      }
      console.log(`Capture ${size} → ${outputDirectory}`);
      const child = spawn(
        process.execPath,
        [
          harness,
          "--executable",
          executable,
          "--output-dir",
          outputDirectory,
          "--working-dir",
          repositoryRoot,
          "--surface",
          "editing-studio-frame",
          "--size",
          size,
          "--project-state",
          "active",
          "--project-title",
          projectTitle,
          "--studio-fixture",
          "empty",
          "--theme",
          "dark",
        ],
        {
          cwd: repositoryRoot,
          env: resourceLeaseEnvironment(),
          stdio: "inherit",
          windowsHide: true,
        },
      );
      const unregister = await registerResourceProcess(child.pid);
      let exitCode;
      try {
        exitCode = await new Promise((resolve, reject) => {
          child.once("error", reject);
          child.once("exit", resolve);
        });
      } finally {
        await unregister();
      }
      if (exitCode !== 0) throw new Error(`La capture ${size} s’est terminée avec le code ${exitCode}.`);
    }
  },
);
