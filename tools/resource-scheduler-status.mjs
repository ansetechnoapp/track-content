#!/usr/bin/env node

import { getResourceSchedulerStatus } from "./resource-scheduler.mjs";

const status = await getResourceSchedulerStatus();
const active = status.active.filter((lease) => !lease.pids.includes(process.pid));
console.log(`Mémoire libre : ${status.availableMemoryMiB} Mio`);
console.log(`Réserve minimale : ${status.limits.minimumFreeMemoryMiB} Mio`);
console.log(`Plafond CPU : ${status.limits.cpuThreads} threads`);
if (!active.length) {
  console.log("Aucune ressource réservée.");
} else {
  console.log("Réservations actives :");
  for (const lease of active) {
    console.log(`- ${lease.resources.profile} · ${lease.resources.memoryMiB} Mio · ${lease.resources.cpuThreads} threads · ${lease.resources.locks.join(", ") || "sans verrou exclusif"} · PID ${lease.pids.join(", ")}`);
  }
}
