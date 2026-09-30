#!/usr/bin/env node

import { spawn } from "node:child_process";
import { mkdir, stat } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import {
  registerResourceProcess,
  resourceLeaseEnvironment,
  withResourceLease,
} from "../../tools/resource-scheduler.mjs";

const MODEL = "qwen3.5:2b-q4_K_M";
const HOST = "http://127.0.0.1:11435";
const MAX_ERROR_BODY = 4_000;
const abortController = new AbortController();
process.once("SIGINT", () => abortController.abort());
process.once("SIGTERM", () => abortController.abort());

const classificationSchema = {
  type: "object",
  additionalProperties: false,
  required: ["label", "promise", "audience", "editorial_angle", "inputs_used", "source_gaps", "agent_created_assets", "open_questions"],
  properties: {
    label: { type: "string", minLength: 1, maxLength: 100 },
    promise: { type: "string", minLength: 10, maxLength: 600 },
    audience: { type: "string", minLength: 2, maxLength: 300 },
    editorial_angle: { type: "string", minLength: 2, maxLength: 500 },
    inputs_used: { type: "array", maxItems: 50, items: { type: "object", additionalProperties: false, required: ["input_id", "purpose"], properties: { input_id: { type: "string", enum: ["application_capture"] }, purpose: { type: "string", minLength: 2, maxLength: 400 } } } },
    source_gaps: { type: "array", maxItems: 50, items: { type: "string", minLength: 2, maxLength: 400 } },
    agent_created_assets: { type: "array", maxItems: 50, items: { type: "object", additionalProperties: false, required: ["asset_type", "purpose"], properties: { asset_type: { enum: ["image", "video", "audio", "diagram", "text"] }, purpose: { type: "string", minLength: 2, maxLength: 400 } } } },
    open_questions: { type: "array", maxItems: 50, items: { type: "string", minLength: 2, maxLength: 400 } },
  },
};

const productionPlanSchema = {
  type: "object",
  additionalProperties: false,
  required: ["objective", "duration_seconds", "segments"],
  properties: {
    objective: { type: "string", minLength: 5, maxLength: 800 },
    duration_seconds: { type: "integer", minimum: 1, maximum: 3600 },
    segments: {
      type: "array", minItems: 1, maxItems: 200,
      items: {
        type: "object", additionalProperties: false,
        required: ["id", "duration_seconds", "purpose", "narration", "on_screen_text", "visuals", "annotations"],
        properties: {
          id: { type: "string", pattern: "^[A-Za-z0-9_-]{1,64}$" },
          duration_seconds: { type: "integer", minimum: 1, maximum: 600 },
          purpose: { type: "string", minLength: 2, maxLength: 500 },
          narration: { type: "string", maxLength: 5000 },
          on_screen_text: { type: "array", maxItems: 50, items: { type: "string", minLength: 1, maxLength: 240 } },
          visuals: {
            type: "array", minItems: 1, maxItems: 10,
            items: {
              type: "object", additionalProperties: false,
              required: ["method", "description", "source_input_ids", "generation_prompt"],
              properties: {
                method: { enum: ["user_capture", "existing_media", "agent_generated_image", "agent_generated_video", "capcut_native", "chart_or_diagram", "split_screen"] },
                description: { type: "string", minLength: 2, maxLength: 1000 },
                source_input_ids: { type: "array", maxItems: 20, items: { type: "string", enum: ["application_capture"] } },
                generation_prompt: { type: "string", maxLength: 4000 },
              },
            },
          },
          annotations: {
            type: "array", maxItems: 30,
            items: { type: "object", additionalProperties: false, required: ["text", "placement"], properties: { text: { type: "string", minLength: 1, maxLength: 240 }, placement: { enum: ["top", "center", "bottom", "left", "right", "follow_target"] } } },
          },
        },
      },
    },
  },
};

function appDataPath(...parts) {
  const base = process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local");
  return path.join(base, "TrackContent", "NativePrototype", ...parts);
}

async function ensureRuntime() {
  const executable = appDataPath("runtime", "ollama-v0.35.0", "cpu", "ollama.exe");
  try { await stat(executable); } catch { throw new Error(`Runtime Ollama portable introuvable : ${executable}`); }
  return executable;
}

async function requestJson(route, body, { timeoutMs = 45 * 60 * 1000 } = {}) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  const abortRequest = () => controller.abort();
  abortController.signal.addEventListener("abort", abortRequest, { once: true });
  try {
    const response = await fetch(`${HOST}${route}`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
      signal: controller.signal,
    });
    const text = await response.text();
    if (!response.ok) throw new Error(`Ollama ${route} (${response.status}) : ${text.slice(0, MAX_ERROR_BODY)}`);
    return JSON.parse(text);
  } finally {
    clearTimeout(timer);
    abortController.signal.removeEventListener("abort", abortRequest);
  }
}

async function pullModel() {
  const response = await fetch(`${HOST}/api/pull`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ model: MODEL, stream: true }),
    signal: abortController.signal,
  });
  if (!response.ok || !response.body) throw new Error(`Le téléchargement du modèle a échoué (${response.status}).`);
  const reader = response.body.getReader();
  const decoder = new TextDecoder();
  let buffer = "";
  let lastReport = "";
  for (;;) {
    const { done, value } = await reader.read();
    buffer += decoder.decode(value || new Uint8Array(), { stream: !done });
    const lines = buffer.split("\n");
    buffer = lines.pop() || "";
    for (const line of lines) {
      if (!line.trim()) continue;
      const update = JSON.parse(line);
      if (update.error) throw new Error(`Téléchargement du modèle : ${update.error}`);
      const total = Number(update.total || 0);
      const completed = Number(update.completed || 0);
      const percent = total > 0 ? Math.floor((completed / total) * 100) : null;
      const report = `${update.status || "progression"}${percent === null ? "" : ` ${percent}%`}`;
      if (report !== lastReport) {
        process.stderr.write(`${report}\n`);
        lastReport = report;
      }
    }
    if (done) break;
  }
}

async function waitForServer(child, stderrTail) {
  const deadline = Date.now() + 30_000;
  while (Date.now() < deadline) {
    if (child.exitCode !== null) throw new Error(`Ollama s’est arrêté au démarrage : ${stderrTail()}`);
    try {
      const response = await fetch(`${HOST}/api/version`, { signal: AbortSignal.timeout(1_000) });
      if (response.ok) return;
    } catch { /* The local server is still starting. */ }
    await new Promise((resolve) => setTimeout(resolve, 300));
  }
  throw new Error(`Délai de démarrage Ollama dépassé : ${stderrTail()}`);
}

async function stopTree(pid) {
  if (process.platform !== "win32" || !Number.isInteger(pid)) return;
  await new Promise((resolve) => {
    const killer = spawn("taskkill.exe", ["/PID", String(pid), "/T", "/F"], { windowsHide: true, stdio: "ignore" });
    killer.once("error", resolve);
    killer.once("close", resolve);
  });
}

async function withServer(operation) {
  const executable = await ensureRuntime();
  const modelsPath = appDataPath("models");
  await mkdir(modelsPath, { recursive: true });

  const existing = await fetch(`${HOST}/api/version`, { signal: AbortSignal.timeout(1_000) }).then((r) => r.ok).catch(() => false);
  if (existing) throw new Error(`Un service répond déjà sur ${HOST}; le test refuse d’utiliser un serveur qu’il n’a pas démarré.`);

  await withResourceLease({
    profile: "local-model-inference",
    memoryMiB: 4096,
    cpuThreads: 4,
    locks: ["local-llm"],
  }, async () => {
    const env = resourceLeaseEnvironment({
      ...process.env,
      OLLAMA_HOST: "127.0.0.1:11435",
      OLLAMA_MODELS: modelsPath,
      OLLAMA_KEEP_ALIVE: "0",
      OLLAMA_NUM_PARALLEL: "1",
      OLLAMA_MAX_LOADED_MODELS: "1",
      OLLAMA_FLASH_ATTENTION: "0",
    });
    const child = spawn(executable, ["serve"], { cwd: path.dirname(executable), env, windowsHide: true, stdio: ["ignore", "ignore", "pipe"] });
    if (!child.pid) throw new Error("Windows n’a pas démarré le serveur Ollama local.");
    let tail = "";
    child.stderr.setEncoding("utf8").on("data", (chunk) => { tail = `${tail}${chunk}`.slice(-MAX_ERROR_BODY); });
    let unregister;
    try {
      unregister = await registerResourceProcess(child.pid);
      await waitForServer(child, () => tail.trim());
      await operation();
    } finally {
      await stopTree(child.pid);
      await unregister?.();
    }
  }, {
    signal: abortController.signal,
    onWaiting: () => process.stderr.write("En attente du bail RAM/CPU et du verrou local-llm…\n"),
    onAcquired: () => process.stderr.write("Bail RAM/CPU acquis pour l’inférence locale.\n"),
  });
}

function responseMetrics(response) {
  const seconds = (nanoseconds) => Number.isFinite(nanoseconds) ? Number((nanoseconds / 1e9).toFixed(2)) : null;
  const outputSeconds = seconds(response.eval_duration);
  return {
    load_seconds: seconds(response.load_duration),
    prompt_seconds: seconds(response.prompt_eval_duration),
    generation_seconds: outputSeconds,
    total_seconds: seconds(response.total_duration),
    input_tokens: response.prompt_eval_count ?? null,
    output_tokens: response.eval_count ?? null,
    output_tokens_per_second: outputSeconds && response.eval_count ? Number((response.eval_count / outputSeconds).toFixed(2)) : null,
  };
}

function parseStructuredResult(taskName, response) {
  const content = response.message?.content;
  if (typeof content !== "string" || !content.trim()) {
    throw new Error(`${taskName} : réponse vide (raison=${response.done_reason || "inconnue"}, tokens=${response.eval_count ?? "?"}, caractères de réflexion=${response.message?.thinking?.length ?? 0}).`);
  }
  try {
    return JSON.parse(content);
  } catch {
    throw new Error(`${taskName} : JSON incomplet ou invalide (raison=${response.done_reason || "inconnue"}, tokens=${response.eval_count ?? "?"}, caractères=${content.length}); fin=${content.slice(-160)}`);
  }
}

async function classify() {
  const prompt = [
    "Brief : créer un tutoriel vertical d’environ 45 secondes en français pour débutants sur les sous-titres automatiques dans CapCut Desktop.",
    "Montrer la génération des sous-titres, une correction manuelle, puis un contrôle avant export 9:16. La capture vidéo réelle sera fournie par l’utilisateur plus tard; aucune capture n’est présente durant ce test.",
    "Approche de recette : tutoriel logiciel par capture réelle, avec annotations et schémas sobres. CapCut est l’éditeur final. N’invente pas de libellés précis d’interface que la capture absente ne permet pas de vérifier.",
    "Entrée déclarée : application_capture = « capture utilisateur à fournir avant le montage ».",
    "Label = famille « tutoriel logiciel », promesse = résultat d’apprentissage concret, angle = choix éditorial propre à ce sujet. Ne recopie aucune instruction de rôle ou de méthode dans les champs. input_id doit être application_capture pour la seule source déclarée. agent_created_assets doit être une liste vide : ce sujet ne demande aucun média généré.",
    "Retourne uniquement les champs du JSON Schema, en français. Indique explicitement les informations manquantes.",
  ].join("\n");
  const response = await requestJson("/api/chat", {
    model: MODEL,
    stream: false,
    format: classificationSchema,
    think: false,
    keep_alive: "5m",
    messages: [
      { role: "system", content: "Classe le sujet du brief et définis son angle éditorial. N’écris pas des consignes à l’agent dans le label, la promesse ou l’angle. Distingue la source déclarée des éléments réellement observés. Réponds en français." },
      { role: "user", content: prompt },
    ],
    options: { temperature: 0, num_ctx: 4096, num_predict: 1200, num_thread: 4, seed: 42 },
  });
  return { result: parseStructuredResult("Classification", response), metrics: responseMetrics(response) };
}

async function plan(classification) {
  const prompt = [
    "Brief : tutoriel vertical 9:16 d’environ 45 secondes, en français, pour débutants; démontrer les sous-titres automatiques de CapCut Desktop, une correction manuelle puis le contrôle avant export.",
    "L’approche retenue est capture réelle + annotations natives CapCut + un schéma seulement si utile. La vraie capture utilisateur sera fournie ultérieurement; elle n’est pas disponible durant cet essai.",
    "Aucune image ou vidéo générée n’est requise pour ce tutoriel. N’invente pas de noms de boutons, d’onglets ou de menus. Ne donne aucune action du type « Cliquez sur [libellé] ». Écris un emplacement à compléter, par exemple « repère à placer après vérification de la capture ». La capture sera observée avant de remplacer ces repères.",
    "La piste de montage finale sera faite uniquement dans CapCut. Ne crée pas de commandes ni d’étapes de montage exécutables. Le plan est une proposition à faire relire.",
    "Classification acceptée comme contexte :",
    JSON.stringify(classification),
    "Produis exactement 3 segments : intro=10 secondes, démonstration=20 secondes, vérification/export=15 secondes. La durée totale doit donc être 45 secondes. Chaque segment doit proposer au moins un visuel cohérent. Utilise `user_capture` avec source_input_ids=[\"application_capture\"] pour les démonstrations réelles; les annotations doivent rester sobres et ne contenir aucun libellé supposé d’interface. generation_prompt doit rester vide pour les visuels non générés.",
    "Retourne exclusivement un objet conforme au JSON Schema, sans markdown ni texte hors JSON.",
  ].join("\n");
  const response = await requestJson("/api/chat", {
    model: MODEL,
    stream: false,
    format: productionPlanSchema,
    think: false,
    keep_alive: "5m",
    messages: [
      { role: "system", content: "Tu es un concepteur de storyboards précis. Distingue les faits fournis des éléments à valider sur la capture. Priorise la preuve réelle pour les tutoriels logiciels. Réponds en français." },
      { role: "user", content: prompt },
    ],
    options: { temperature: 0, num_ctx: 4096, num_predict: 3600, num_thread: 4, seed: 42 },
  });
  return { result: parseStructuredResult("Storyboard", response), metrics: responseMetrics(response) };
}

async function run() {
  const [command] = process.argv.slice(2);
  if (!new Set(["pull", "benchmark"]).has(command)) {
    throw new Error("Usage: node local-model-spike.mjs <pull|benchmark>");
  }
  await withServer(async () => {
    if (command === "pull") {
      await pullModel();
      process.stdout.write(`${JSON.stringify({ pulled: true, model: MODEL, models_path: appDataPath("models") }, null, 2)}\n`);
      return;
    }
    const classification = await classify();
    const productionPlan = await plan(classification.result);
    const durationSum = productionPlan.result.segments.reduce((sum, segment) => sum + segment.duration_seconds, 0);
    const storyboardText = productionPlan.result.segments.flatMap((segment) => [
      segment.purpose,
      segment.narration,
      ...segment.on_screen_text,
      ...segment.visuals.map((visual) => visual.description),
      ...segment.annotations.map((annotation) => annotation.text),
    ]).join("\n");
    const unverifiedInterfaceClaims = [...new Set(storyboardText.match(/.{0,45}\b(?:cliquez? sur|cliquer sur|bouton|onglet|barre latérale|menu déroulant|option du format|option de sélection)\b.{0,75}/gi) || [])];
    const report = {
      model: MODEL,
      limitations: ["Essai textuel sans capture CapCut réelle; ne mesure pas la compréhension visuelle."],
      classification,
      production_plan: productionPlan,
      checks: {
        classification_shape: Object.keys(classification.result).sort().join(",") === "agent_created_assets,audience,editorial_angle,inputs_used,label,open_questions,promise,source_gaps",
        classification_input_ids_valid: classification.result.inputs_used.every((input) => input.input_id === "application_capture"),
        no_agent_generated_video_or_image_requested: !classification.result.agent_created_assets.some((asset) => ["image", "video"].includes(asset.asset_type)),
        total_duration_seconds: durationSum,
        duration_matches: durationSum === productionPlan.result.duration_seconds,
        source_visuals_reference_capture: productionPlan.result.segments.every((segment) => segment.visuals.some((visual) => visual.method !== "user_capture" || visual.source_input_ids.includes("application_capture"))),
        production_source_ids_valid: productionPlan.result.segments.every((segment) => segment.visuals.every((visual) => visual.source_input_ids.every((inputId) => inputId === "application_capture"))),
        generated_media_count: productionPlan.result.segments.flatMap((segment) => segment.visuals).filter((visual) => ["agent_generated_image", "agent_generated_video"].includes(visual.method)).length,
        unverified_interface_claims: unverifiedInterfaceClaims,
      },
    };
    process.stdout.write(`${JSON.stringify(report, null, 2)}\n`);
  });
}

run().catch((error) => {
  process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
  process.exitCode = 2;
});
