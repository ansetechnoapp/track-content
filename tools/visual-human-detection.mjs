import { existsSync } from "node:fs";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { registerResourceProcess, resourceLeaseEnvironment, withResourceLease } from "./resource-scheduler.mjs";

function canRun(command, args = ["--version"]) {
  const result = spawnSync(command, args, { stdio: "ignore", windowsHide: true, timeout: 5000 });
  return !result.error && (result.status === 0 || result.status === 1);
}

function canImportOnnxRuntime(command, prefix = []) {
  return canRun(command, [...prefix, "-c", "import onnxruntime"]);
}

export function resolveVisualHumanPython() {
  const configured = process.env.VISUAL_DETECTION_PYTHON;
  const localCandidates = [
    path.join(process.cwd(), ".venv-ina-speech", "Scripts", "python.exe"),
    path.join(process.cwd(), ".venv-ina-speech", "bin", "python"),
  ];
  for (const candidate of [configured, ...localCandidates].filter(Boolean)) {
    if (existsSync(candidate) && canImportOnnxRuntime(candidate)) return { command: candidate, prefix: [] };
  }
  if (canImportOnnxRuntime("python")) return { command: "python", prefix: [] };
  if (canImportOnnxRuntime("py", ["-3"])) return { command: "py", prefix: ["-3"] };
  return null;
}

export function resolveVisualHumanModel() {
  const configured = process.env.VISUAL_HUMAN_MODEL_PATH;
  const candidate = configured || path.join(process.cwd(), "tools", "models", "yolov8n.onnx");
  return existsSync(candidate) ? candidate : null;
}

export function visualHumanStatus() {
  const python = resolveVisualHumanPython();
  const model = resolveVisualHumanModel();
  return { ready: Boolean(python && model), python: python?.command || null, model };
}

function runVisualCommand(command, args, cwd) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd, stdio: ["ignore", "pipe", "pipe"], windowsHide: true, env: resourceLeaseEnvironment() });
    let stdout = "";
    let stderr = "";
    let unregister = () => undefined;
    child.stdout.on("data", (chunk) => { stdout += chunk.toString(); });
    child.stderr.on("data", (chunk) => { stderr += chunk.toString(); });
    child.on("error", (error) => { void unregister(); reject(error); });
    child.on("exit", (code) => {
      void unregister();
      if (code === 0) resolve({ stdout, stderr });
      else {
        const error = new Error(`Détection visuelle échouée (${code ?? "code inconnu"}). ${stderr.trim().slice(-1000)}`);
        error.stdout = stdout;
        error.stderr = stderr;
        reject(error);
      }
    });
    if (child.pid) void registerResourceProcess(child.pid).then((release) => { unregister = release; }).catch((error) => {
      child.kill();
      reject(error);
    });
  });
}

export async function detectVisibleHumanSegments({ inputPath, tempDir, ffmpeg, sampleFps = 1, confidence = 0.42 } = {}) {
  const python = resolveVisualHumanPython();
  const model = resolveVisualHumanModel();
  if (!python || !model) return { status: "unavailable", ranges: [], model, python: python?.command || null };
  const script = path.join(process.cwd(), "tools", "visual-human-detection.py");
  if (!existsSync(script)) return { status: "unavailable", ranges: [], model, python: python.command };
  const reportPath = path.join(tempDir, "visual-human.json");
  return withResourceLease(
    { profile: "inference", memoryMiB: 2048, cpuThreads: 2, locks: ["heavy-render"] },
    async () => {
      await runVisualCommand(python.command, [
        ...python.prefix,
        script,
        inputPath,
        "--model",
        model,
        "--ffmpeg",
        ffmpeg,
        "--sample-fps",
        String(sampleFps),
        "--confidence",
        String(confidence),
        "--json",
        reportPath,
      ], tempDir);
      const payload = JSON.parse(await readFile(reportPath, "utf8"));
      const ranges = (Array.isArray(payload?.ranges) ? payload.ranges : [])
        .map((range) => ({ start: Number(range?.start), end: Number(range?.end) }))
        .filter((range) => Number.isFinite(range.start) && Number.isFinite(range.end) && range.end > range.start);
      return {
        status: "used",
        ranges,
        model,
        python: python.command,
        duration: Number(payload?.duration) || 0,
        sampleFps: Number(payload?.sampleFps) || sampleFps,
        sampleCount: Number(payload?.sampleCount) || 0,
        positiveCount: Number(payload?.positiveCount) || 0,
        elapsedSeconds: Number(payload?.elapsedSeconds) || 0,
      };
    },
  );
}
