import { existsSync } from "node:fs";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { runLocalCommand } from "./local-process.mjs";
import { withResourceLease } from "./resource-scheduler.mjs";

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

export function visualSampleCoverageIsComplete(payload) {
  const duration = Number(payload?.duration);
  const sampleFps = Number(payload?.sampleFps);
  const sampleCount = payload?.sampleCount;
  if (!Number.isFinite(duration) || duration <= 0
      || !Number.isFinite(sampleFps) || sampleFps <= 0
      || !Number.isSafeInteger(sampleCount) || sampleCount < 1) {
    return false;
  }
  const expected = Math.max(1, Math.ceil(duration * sampleFps - 1e-9));
  return sampleCount >= expected;
}

function runVisualCommand(command, args, cwd) {
  return runLocalCommand(command, args, {
    cwd,
    timeoutMs: 30 * 60 * 1000,
    maxStdoutBytes: 4_000,
    maxStderrBytes: 20_000,
    resources: { profile: "inference", memoryMiB: 2048, cpuThreads: 2, locks: ["heavy-render"] },
  }).then((result) => {
    if (result.code !== 0) {
      const error = new Error(`Détection visuelle échouée (${result.code}). ${result.stderr.trim().slice(-1000)}`);
      error.stdout = result.stdout;
      error.stderr = result.stderr;
      error.code = result.code;
      throw error;
    }
    return result;
  });
}

export async function detectVisibleHumanSegments({ inputPath, tempDir, ffmpeg, sampleFps = 1, confidence = 0.42, startTime = 0, duration = null, onResourceWaiting, onResourceAcquired } = {}) {
  if (!Number.isFinite(startTime) || startTime < 0) throw new Error("La borne de départ de la détection visuelle est invalide.");
  if (duration !== null && (!Number.isFinite(duration) || duration <= 0)) throw new Error("La durée de la détection visuelle doit être positive.");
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
        "--start-time",
        String(startTime),
        ...(duration === null ? [] : ["--duration", String(duration)]),
        "--json",
        reportPath,
      ], tempDir);
      const payload = JSON.parse(await readFile(reportPath, "utf8"));
      if (payload?.schema !== "visual-human-v1"
          || !Number.isSafeInteger(payload.sampleCount)
          || payload.sampleCount < 1
          || !Array.isArray(payload.ranges)) {
        throw new Error("Le détecteur visuel n’a pas fourni d’images analysables.");
      }
      if (!visualSampleCoverageIsComplete(payload)) {
        throw new Error("Le détecteur visuel n’a pas couvert toute la portion du clip; classe manuellement les passages parlés.");
      }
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
    { onWaiting: onResourceWaiting, onAcquired: onResourceAcquired },
  );
}
