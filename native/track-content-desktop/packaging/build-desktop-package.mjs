import path from "node:path";
import os from "node:os";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { runLocalCommand } from "../../../tools/local-process.mjs";
import { DESKTOP_DIR_CANDIDATES, desktopRoot } from "../../../tools/desktop-root.mjs";

export function resolvePackageBuildResources(env = process.env) {
  const logicalThreads = typeof os.availableParallelism === "function" ? os.availableParallelism() : os.cpus().length;
  const configuredValue = String(env.TRACK_RESOURCE_CPU_THREADS ?? "");
  const configuredThreads = /^\d+$/u.test(configuredValue) ? Number(configuredValue) : Number.NaN;
  const localLimit = Number.isInteger(configuredThreads) && configuredThreads > 0
    ? configuredThreads
    : Math.max(1, Math.floor(logicalThreads / 2));
  return {
    profile: "desktop-package-build",
    memoryMiB: 4096,
    cpuThreads: Math.max(1, localLimit),
    locks: ["heavy-render", "cargo-target:native-track-content-desktop"],
  };
}

const REPO_ROOT = path.resolve(fileURLToPath(new URL("../../../", import.meta.url)));
const BUILD_SCRIPT = path.join(desktopRoot(REPO_ROOT), "packaging", "Build-DesktopPackage.ps1");

function pathIsWithin(candidate, parent) {
  const relative = path.relative(path.resolve(parent), path.resolve(candidate));
  return relative === "" || (!path.isAbsolute(relative) && relative !== ".." && !relative.startsWith(`..${path.sep}`));
}

export function assertSafePackageOutputRoot(outputRoot, sourceRoot = REPO_ROOT, runtimeRoot = undefined) {
  if (!path.isAbsolute(outputRoot)) throw new Error("--output-root doit être un chemin absolu.");
  const output = path.resolve(outputRoot);
  const source = path.resolve(sourceRoot);
  const runtime = path.resolve(runtimeRoot || path.join(desktopRoot(source), "runtime"));
  const recursiveCopyRoots = [
    ["tools", path.join(source, "tools")],
    ["backend/domain", path.join(source, "backend", "domain")],
    // Les deux dispositions : un instantané source peut précéder le déplacement.
    ...DESKTOP_DIR_CANDIDATES.map((directory) => ["resources", path.join(source, directory, "resources")]),
    ...DESKTOP_DIR_CANDIDATES.map((directory) => ["runtime", path.join(source, directory, "runtime")]),
    ["frontend/desktop-ui", path.join(source, "frontend", "desktop-ui")],
    ["runtime", runtime],
  ];
  const unsafeSource = recursiveCopyRoots.find(([, root]) => pathIsWithin(output, root));
  if (unsafeSource) {
    throw new Error(`--output-root ne peut pas se trouver dans un arbre recopié (${unsafeSource[0]}).`);
  }
  return output;
}

export function parseBuildArguments(args) {
  const parameters = new Map([
    ["--output-root", "OutputRoot"],
    ["--runtime-root", "RuntimeRoot"],
    ["--model-root", "ModelRoot"],
    ["--source-root", "SourceRoot"],
    ["--resume-staging-root", "ResumeStagingRoot"],
  ]);
  const values = new Map();
  const forwardedArgs = args[0] === "--" ? args.slice(1) : args;
  for (let index = 0; index < forwardedArgs.length; index += 1) {
    const parameter = parameters.get(forwardedArgs[index]);
    if (!parameter || values.has(parameter) || !forwardedArgs[index + 1] || forwardedArgs[index + 1].startsWith("--")) {
      throw new Error("Usage : pnpm desktop:package-build -- --output-root <dossier-absolu> [--runtime-root <dossier>] [--model-root <dossier>] [--source-root <snapshot>] [--resume-staging-root <staging>]");
    }
    values.set(parameter, forwardedArgs[index + 1]);
    index += 1;
  }
  if (!values.has("OutputRoot")) throw new Error("--output-root est requis.");
  for (const [parameter, value] of values) {
    if (!path.isAbsolute(value)) throw new Error(`--${parameter.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)} doit être un chemin absolu.`);
  }
  const parsedParameters = Object.fromEntries([...values].map(([key, value]) => [key, path.resolve(value)]));
  parsedParameters.OutputRoot = assertSafePackageOutputRoot(
    parsedParameters.OutputRoot,
    parsedParameters.SourceRoot || REPO_ROOT,
    parsedParameters.RuntimeRoot,
  );
  return parsedParameters;
}

export async function buildDesktopPackage({ OutputRoot, RuntimeRoot, ModelRoot, SourceRoot, ResumeStagingRoot }) {
  const safeOutputRoot = assertSafePackageOutputRoot(OutputRoot, SourceRoot || REPO_ROOT, RuntimeRoot);
  const resources = resolvePackageBuildResources();
  const powershell = path.join(
    process.env.SystemRoot || "C:\\Windows",
    "System32",
    "WindowsPowerShell",
    "v1.0",
    "powershell.exe",
  );
  const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", BUILD_SCRIPT, "-OutputRoot", safeOutputRoot];
  for (const [parameter, value] of Object.entries({ RuntimeRoot, ModelRoot, SourceRoot, ResumeStagingRoot })) {
    if (value) args.push(`-${parameter}`, value);
  }
  const result = await runLocalCommand(
    powershell,
    args,
    {
      cwd: REPO_ROOT,
      timeoutMs: 3 * 60 * 60 * 1000,
      waitTimeoutMs: 3 * 60 * 60 * 1000,
      maxStdoutBytes: 250_000,
      maxStderrBytes: 250_000,
      resources,
      additionalEnv: { TRACK_RESOURCE_CPU_THREADS: String(resources.cpuThreads) },
      onResourceWaiting: () => process.stderr.write("Build Desktop en attente du bail partagé (RAM, CPU et verrou Cargo)…\n"),
      onResourceAcquired: () => process.stderr.write("Bail partagé obtenu; démarrage de l’assembleur Desktop.\n"),
    },
  );
  if (result.stdout) process.stdout.write(result.stdout);
  if (result.stderr) process.stderr.write(result.stderr);
  return result.code;
}

async function main() {
  if (process.platform !== "win32") throw new Error("L’assembleur Desktop cible Windows.");
  const parameters = parseBuildArguments(process.argv.slice(2));
  process.exitCode = await buildDesktopPackage(parameters);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  });
}
