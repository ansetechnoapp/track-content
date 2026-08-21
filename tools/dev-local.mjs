#!/usr/bin/env node

import { spawn } from "node:child_process";

const appPort = process.env.TRACK_APP_PORT || "3100";
const renderer = spawn(process.execPath, ["tools/video-render-server.mjs"], { stdio: "inherit", windowsHide: true });
const speech = spawn(process.execPath, ["tools/speech-removal-server.mjs"], { stdio: "inherit", windowsHide: true });
const app = process.platform === "win32"
  ? spawn("cmd.exe", ["/d", "/s", "/c", `npm run dev:app -- --port ${appPort}`], { stdio: "inherit", windowsHide: true })
  : spawn("npm", ["run", "dev:app", "--", "--port", appPort], { stdio: "inherit" });
let shuttingDown = false;

function shutdown(code = 0) {
  if (shuttingDown) return;
  shuttingDown = true;
  renderer.kill();
  speech.kill();
  app.kill();
  process.exit(code);
}

process.once("SIGINT", () => shutdown(0));
process.once("SIGTERM", () => shutdown(0));
app.once("exit", (code) => shutdown(code || 0));
renderer.once("error", (error) => { console.error(`[video-render] ${error.message}`); shutdown(1); });
speech.once("error", (error) => { console.error(`[speech-remove] ${error.message}`); shutdown(1); });
