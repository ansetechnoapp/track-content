#!/usr/bin/env node

import { createRequire, Module } from "node:module";
import path from "node:path";
import { realpathSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { initializeWorktreeRuntime } from "./worktree-runtime.mjs";

const profile = initializeWorktreeRuntime();
const projectRoot = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const projectRequire = createRequire(path.join(projectRoot, "package.json"));
const vinextRoot = realpathSync(path.join(projectRoot, "node_modules", "vinext"));
const viteEntry = realpathSync(projectRequire.resolve("vite"));
const appPort = profile.ports.TRACK_APP_PORT;
const appHost = "127.0.0.1";
const args = process.argv.slice(2).filter((argument) => argument !== "--");

for (let index = 0; index < args.length; index += 1) {
  const argument = args[index];
  if (argument === "--port" || argument === "-p") {
    const requestedPort = args[index + 1];
    if (requestedPort && Number(requestedPort) !== appPort) {
      throw new Error(`Le port app est fixé à ${appPort} dans le .env racine de ce worktree.`);
    }
    index += requestedPort ? 1 : 0;
  } else if (argument.startsWith("--port=")) {
    if (Number(argument.slice("--port=".length)) !== appPort) {
      throw new Error(`Le port app est fixé à ${appPort} dans le .env racine de ce worktree.`);
    }
  } else if (argument === "--hostname" || argument === "--host") {
    index += 1;
  } else if (argument === "--strictPort") {
    // The .env port is always used with Vite's strict port behavior.
  } else if (!argument.startsWith("--hostname=") && !argument.startsWith("--host=")) {
    throw new Error(`Option dev:app non prise en charge : ${argument}`);
  }
}

process.env.PATH = [path.join(projectRoot, "node_modules", ".bin"), process.env.PATH]
  .filter(Boolean)
  .join(path.delimiter);
process.env.NODE_PATH = [
  path.join(vinextRoot, "dist", "node_modules"),
  path.join(vinextRoot, "node_modules"),
  path.dirname(vinextRoot),
  path.join(projectRoot, "node_modules", ".pnpm", "node_modules"),
  process.env.NODE_PATH,
].filter(Boolean).join(path.delimiter);
Module._initPaths();

const importVinextModule = (relativePath) => import(
  pathToFileURL(path.join(vinextRoot, "dist", relativePath)).href
);

let server;
let lockfile;
try {
  console.log("[app] chargement des outils de configuration Vinext…");
  const { loadDotenv } = await importVinextModule("config/dotenv.js");
  const { ensureViteConfigCompatibility } = await importVinextModule("utils/project.js");
  const lockModule = await importVinextModule("server/dev-lockfile.js");

  loadDotenv({ root: projectRoot, mode: "development" });
  const compatibility = ensureViteConfigCompatibility(projectRoot);
  if (compatibility?.addedTypeModule) {
    console.warn('[vinext] Added "type": "module" to package.json for Vite config loading.');
  }
  for (const [oldName, newName] of compatibility?.renamed ?? []) {
    console.warn(`[vinext] Renamed ${oldName} → ${newName} for Vite config loading.`);
  }

  console.log("[app] chargement de Vite…");
  const vite = await import(pathToFileURL(viteEntry).href);

  const startedAt = Date.now();
  const initialUrl = `http://${appHost}:${appPort}`;
  const acquired = lockModule.tryAcquireLockfile({
    root: projectRoot,
    info: {
      pid: process.pid,
      port: appPort,
      hostname: appHost,
      appUrl: initialUrl,
      startedAt,
      cwd: projectRoot,
    },
  });
  if (!acquired.ok) {
    throw new Error(lockModule.formatAlreadyRunningError({
      existing: acquired.existing,
      cwd: projectRoot,
      lockfilePath: acquired.lockfilePath,
    }));
  }
  lockfile = acquired.lockfile;

  console.log(`[app] préparation de vite.config.ts…`);
  server = await vite.createServer({
    root: projectRoot,
    mode: "development",
    server: {
      host: appHost,
      port: appPort,
      strictPort: true,
    },
  });

  console.log(`[app] démarrage du serveur sur 127.0.0.1:${appPort}…`);
  await server.listen();
  server.printUrls();

  const address = server.httpServer?.address();
  const actualPort = typeof address === "object" && address ? address.port : appPort;
  const host = typeof server.config.server.host === "string"
    ? server.config.server.host
    : server.config.server.host === true ? "0.0.0.0" : "localhost";
  lockfile.update({
    pid: process.pid,
    port: actualPort,
    hostname: host,
    appUrl: `http://${host === "0.0.0.0" ? "localhost" : host}:${actualPort}`,
    startedAt,
    cwd: projectRoot,
  });
} catch (error) {
  lockfile?.release();
  console.error(`[app] démarrage impossible : ${error instanceof Error ? error.stack ?? error.message : String(error)}`);
  process.exitCode = 1;
}
