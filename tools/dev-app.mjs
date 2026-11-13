#!/usr/bin/env node

import { spawn } from "node:child_process";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

const profile = initializeWorktreeRuntime();
const args = process.argv.slice(2).filter((argument) => argument !== "--");
const forwarded = [];
for (let index = 0; index < args.length; index += 1) {
  const argument = args[index];
  if (argument === "--port" || argument === "-p") {
    const requestedPort = args[index + 1];
    if (requestedPort && Number(requestedPort) !== profile.ports.TRACK_APP_PORT) {
      throw new Error(`Le port app est fixé à ${profile.ports.TRACK_APP_PORT} dans le .env racine de ce worktree.`);
    }
    index += requestedPort ? 1 : 0;
  } else if (argument.startsWith("--port=")) {
    if (Number(argument.slice("--port=".length)) !== profile.ports.TRACK_APP_PORT) {
      throw new Error(`Le port app est fixé à ${profile.ports.TRACK_APP_PORT} dans le .env racine de ce worktree.`);
    }
  } else if (argument === "--hostname" || argument === "--host") {
    index += 1;
  } else if (argument === "--strictPort") {
    // The wrapper always adds the strict-port flag after applying the .env value.
  } else if (!argument.startsWith("--hostname=") && !argument.startsWith("--host=")) {
    forwarded.push(argument);
  }
}

const child = spawn("pnpm", ["exec", "vinext", "dev", ...forwarded, "--hostname", "127.0.0.1", "--port", String(profile.ports.TRACK_APP_PORT), "--strictPort"], {
  stdio: "inherit",
  windowsHide: true,
  shell: process.platform === "win32",
  env: process.env,
});
child.once("error", (error) => {
  console.error(`[app] démarrage impossible : ${error.message}`);
  process.exitCode = 1;
});
child.once("exit", (code, signal) => {
  process.exitCode = signal ? 1 : code ?? 1;
});
