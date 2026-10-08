import os from "node:os";

export function resolveHyperFramesRenderCpuThreads({
  logicalThreads = typeof os.availableParallelism === "function" ? os.availableParallelism() : os.cpus().length,
  configuredCpuThreads = process.env.TRACK_RESOURCE_CPU_THREADS,
} = {}) {
  const configured = Number.parseInt(String(configuredCpuThreads || ""), 10);
  const logical = Number(logicalThreads);
  const fallback = Math.max(1, Math.floor((Number.isFinite(logical) && logical >= 1 ? logical : 1) / 2));
  const schedulerLimit = Number.isInteger(configured) && configured >= 1 ? configured : fallback;
  return Math.max(1, Math.min(4, schedulerLimit));
}

export const HYPERFRAMES_RENDER_RESOURCES = Object.freeze({
  profile: "render",
  memoryMiB: 2304,
  cpuThreads: resolveHyperFramesRenderCpuThreads(),
  locks: Object.freeze(["heavy-render"]),
});
