#!/usr/bin/env node

// Faculté CEF du skill google-gemini-tts : pilote la page de démonstration
// Google Text-to-Speech dans le navigateur CEF de Track Content, puis écrit le
// WAV que la page tient dans `ts-app.__data.audio.content.src`
// (`data:audio/wav;base64,...`). Aucune transcription mot à mot : ce parcours
// ne passe ni par l'audit de native-tts-runner.mjs ni par audio.tts-generate.

import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile, mkdir } from "node:fs/promises";
import { spawn } from "node:child_process";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { fileURLToPath } from "node:url";
import { desktopRelative } from "./desktop-root.mjs";

const DEMO_URL = "https://cloud.google.com/text-to-speech";
const DEFAULT_CONTROL = `${desktopRelative(fileURLToPath(new URL("../", import.meta.url)))}/agent-control.mjs`;
const DEFAULT_TIMEOUT_SECONDS = 120;
const MAX_FIELD_BYTES = 4_000;
const MAX_AUDIO_URL_BYTES = 32 * 1024 * 1024;
const POLL_WINDOW_MS = 9_000;

const OPTIONS = {
  "--text": "text",
  "--output": "output",
  "--voice": "voice",
  "--model": "model",
  "--language": "language",
  "--style": "style",
  "--user-authorization": "authorization",
  "--control": "control",
  "--target": "target",
  "--timeout-seconds": "timeoutSeconds",
  "--dry-run": "dryRun",
  "--capture-only": "captureOnly",
};

const AUTHORIZATIONS = new Set(["demande-explicite", "permission-explicite"]);

const REQUIRED_FLAGS = {
  text: "--text",
  output: "--output",
  authorization: "--user-authorization",
};

export function parseArgs(argv) {
  const values = {};
  for (let index = 0; index < argv.length; index += 1) {
    const token = argv[index];
    const key = OPTIONS[token];
    if (!key) throw new Error(`Option inconnue : ${token}. Options : ${Object.keys(OPTIONS).join(", ")}.`);
    if (key === "dryRun" || key === "captureOnly") {
      const next = argv[index + 1];
      if (next === "true" || next === "false") {
        values[key] = next === "true";
        index += 1;
      } else {
        values[key] = true;
      }
      continue;
    }
    const value = argv[index + 1];
    if (value === undefined || value.startsWith("--")) throw new Error(`L'option ${token} attend une valeur.`);
    values[key] = value;
    index += 1;
  }
  for (const [key, flag] of Object.entries(REQUIRED_FLAGS)) {
    if (!values[key]) throw new Error(`Option obligatoire manquante : ${flag}.`);
  }
  if (!AUTHORIZATIONS.has(values.authorization)) {
    throw new Error("--user-authorization doit être demande-explicite ou permission-explicite : la démo est une page Google publique et le texte soumis y sort de la machine.");
  }
  return values;
}

// La page et l'API limitent chacune 4 000 octets pour le texte et pour la
// consigne de style. Mesurer en octets, pas en caractères.
export function validateFields({ text, style }) {
  const textBytes = Buffer.byteLength(text, "utf8");
  if (!text.trim()) throw new Error("Le texte à lire est vide.");
  if (textBytes > MAX_FIELD_BYTES) {
    throw new Error(`Le texte fait ${textBytes} octets ; la démo plafonne à ${MAX_FIELD_BYTES} octets par requête. Découper la narration.`);
  }
  const styleBytes = Buffer.byteLength(style ?? "", "utf8");
  if (styleBytes > MAX_FIELD_BYTES) {
    throw new Error(`La consigne de style fait ${styleBytes} octets ; la démo plafonne à ${MAX_FIELD_BYTES} octets.`);
  }
  return { textBytes, styleBytes };
}

export function decodeAudioDataUrl(source) {
  if (typeof source !== "string" || !source) throw new Error("La page n'expose aucune source audio.");
  if (Buffer.byteLength(source, "utf8") > MAX_AUDIO_URL_BYTES) {
    throw new Error("L'audio exposé par la page dépasse 24 Mio; générer un texte plus court.");
  }
  const match = /^data:audio\/(wav|wave|x-wav);base64,([A-Za-z0-9+/=]+)$/.exec(source);
  if (!match) throw new Error("L'audio de la page n'est pas un data URL WAV base64; refus plutôt qu'une supposition de format.");
  const bytes = Buffer.from(match[2], "base64");
  if (!bytes.length) throw new Error("Le data URL audio est vide.");
  return bytes;
}

export function readWavHeader(bytes) {
  if (bytes.length < 44 || bytes.toString("latin1", 0, 4) !== "RIFF" || bytes.toString("latin1", 8, 12) !== "WAVE") {
    throw new Error("Le bloc audio reçu n'est pas un WAV RIFF/WAVE.");
  }
  let offset = 12;
  let format = null;
  let dataLength = null;
  while (offset + 8 <= bytes.length) {
    const id = bytes.toString("latin1", offset, offset + 4);
    const size = bytes.readUInt32LE(offset + 4);
    const start = offset + 8;
    if (start + size > bytes.length) throw new Error(`En-tête WAV tronqué : sous-bloc ${id}.`);
    if (id === "fmt ") {
      format = {
        channels: bytes.readUInt16LE(start + 2),
        sampleRate: bytes.readUInt32LE(start + 4),
        bitsPerSample: bytes.readUInt16LE(start + 14),
      };
    } else if (id === "data") {
      dataLength = size;
    }
    offset = start + size + (size % 2);
  }
  if (!format || dataLength === null) throw new Error("Le WAV reçu ne contient pas de sous-blocs fmt et data.");
  const bytesPerSecond = (format.channels * format.sampleRate * format.bitsPerSample) / 8;
  return { ...format, dataLength, durationSeconds: Number((dataLength / bytesPerSecond).toFixed(2)) };
}

function decodeJson(text, label) {
  const trimmed = text.trim();
  if (!trimmed) throw new Error(`${label} : sortie vide.`);
  try {
    return JSON.parse(trimmed);
  } catch {
    throw new Error(`${label} : sortie non JSON (${trimmed.slice(0, 300)}).`);
  }
}

async function runControl(control, args) {
  const executable = process.execPath;
  const child = spawn(executable, [control, ...args], { stdio: ["ignore", "pipe", "pipe"] });
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8");
  child.stderr.setEncoding("utf8");
  child.stdout.on("data", (chunk) => { stdout += chunk; });
  child.stderr.on("data", (chunk) => { stderr += chunk; });
  const code = await new Promise((resolve) => child.on("close", resolve));
  if (code !== 0) {
    const detail = (stderr || stdout).trim().slice(0, 600);
    const error = new Error(`agent-control ${args[0]} a échoué (code ${code}) : ${detail}`);
    if (/BROWSER_MANUAL_HANDOFF|manuel/i.test(detail)) error.code = "BROWSER_MANUAL_HANDOFF";
    throw error;
  }
  return stdout;
}

async function cdp(control, request) {
  const directory = await mkdtemp(path.join(os.tmpdir(), "track-content-gemini-demo-"));
  const file = path.join(directory, "request.json");
  try {
    await writeFile(file, JSON.stringify(request));
    const stdout = await runControl(control, ["cdp", file]);
    return decodeJson(stdout, "cdp");
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
}

async function evaluate(control, targetId, expression, { awaitPromise = false } = {}) {
  const response = await cdp(control, {
    surface: "chrome_sites",
    target_id: targetId,
    method: "Runtime.evaluate",
    params: { expression, returnByValue: true, awaitPromise },
  });
  return response.result?.result?.value;
}

const STATE_EXPRESSION = `(() => {
  const app = document.querySelector('ts-app');
  const base = { url: location.href, title: document.title };
  if (!app) return { ...base, hasApp: false };
  const d = app.__data || {};
  return {
    ...base,
    hasApp: true,
    text: d.textInput || '',
    prompt: d.promptInput || '',
    model: d.modelSelected || '',
    voice: d.voiceSelected || '',
    language: d.languageSelected ? (d.languageSelected.name || d.languageSelected.code || '') : '',
    audioState: d.audio ? (d.audio.state || '') : 'idle',
    audioSeconds: d.audio ? (d.audio.duration || 0) : 0,
    captcha: Boolean(d.shouldShowCaptcha),
    error: d.errorMessage || '',
    request: d.requestObject ? JSON.stringify(d.requestObject) : ''
  };
})()`;

async function resolveTarget(control, explicitTarget) {
  if (explicitTarget) return explicitTarget;
  const listTargets = async () => {
    const stdout = await runControl(control, ["targets", "chrome_sites"]);
    return decodeJson(stdout, "targets").targets ?? [];
  };
  const pick = (targets) => targets.find((target) => /text_to_speech\.min\.html|cloud\.google\.com\/text-to-speech/.test(target.url || ""));
  let found = pick(await listTargets());
  if (found) return found.id;
  await runControl(control, ["browser", DEMO_URL]);
  for (let attempt = 0; attempt < 6 && !found; attempt += 1) {
    found = pick(await listTargets());
    if (!found) await new Promise((resolve) => setTimeout(resolve, 2_000));
  }
  if (!found) throw new Error("Aucune page de démo Text-to-Speech dans chrome_sites; ouvrir la page puis relancer.");
  return found.id;
}

function selectionScript({ text, style, model, language, voice }) {
  return `(() => {
    const app = document.querySelector('ts-app');
    if (!app) return { ok: false, reason: 'ts-app absente : la page de démo n’est pas chargée.' };
    const changed = [];
    if (${JSON.stringify(text)} !== null) { app.textInput = ${JSON.stringify(text)}; changed.push('text'); }
    if (${JSON.stringify(style)} !== null) { app.promptInput = ${JSON.stringify(style)}; changed.push('prompt'); }
    const model = ${JSON.stringify(model)};
    if (model) {
      const entry = (app.modelsAvailable || []).find((item) => item && (item.id === model || item.name === model));
      if (!entry) return { ok: false, reason: 'Modèle introuvable dans la page : ' + model + ' — disponibles : ' + (app.modelsAvailable || []).map((item) => item.id).join(', ') };
      app.modelSelected = entry.id;
      changed.push('model');
    }
    const language = ${JSON.stringify(language)};
    if (language) {
      const wanted = language.toLowerCase();
      const entry = (app.languagesAvailable || []).find((item) => item && (String(item.code).toLowerCase() === wanted || String(item.name).toLowerCase() === wanted));
      if (!entry) return { ok: false, reason: 'Langue introuvable dans la page : ' + language };
      app.languageSelected = entry;
      changed.push('language');
    }
    const voice = ${JSON.stringify(voice)};
    if (voice) {
      const pool = (app.variantsAvailable || []).map(String);
      const match = pool.find((id) => id === voice) || pool.find((id) => id.split('-').pop().toLowerCase() === voice.toLowerCase());
      if (!match) return { ok: false, reason: 'Voix introuvable pour la langue courante : ' + voice + ' — disponibles : ' + pool.slice(0, 20).join(', ') };
      app.voiceSelected = match;
      app.__data.voiceTypeSelected = match.includes('Chirp3-HD') ? 'chirp3-hd' : app.__data.voiceTypeSelected;
      changed.push('voice');
    }
    return { ok: true, changed, text: app.__data.textInput || '', prompt: app.__data.promptInput || '' };
  })()`;
}

function speakButtonScript() {
  return `(() => {
    const app = document.querySelector('ts-app');
    if (!app) return { ok: false, reason: 'ts-app absente' };
    const host = app.shadowRoot && app.shadowRoot.querySelector('ts-button');
    const button = (host && host.shadowRoot && host.shadowRoot.querySelector('paper-button')) || (app.shadowRoot && app.shadowRoot.querySelector('paper-button'));
    if (!button) return { ok: false, reason: 'Bouton SPEAK IT introuvable' };
    const rect = button.getBoundingClientRect();
    if (!rect.width || !rect.height) return { ok: false, reason: 'Bouton SPEAK IT non rendu' };
    button.scrollIntoView({ block: 'center' });
    const scrolled = button.getBoundingClientRect();
    return {
      ok: true,
      x: Math.round(scrolled.left + scrolled.width / 2),
      y: Math.round(scrolled.top + scrolled.height / 2),
      disabled: Boolean(button.disabled) || button.classList.contains('state-loading')
    };
  })()`;
}

async function dispatchClick(control, targetId, x, y) {
  for (const [type, buttons] of [["mouseMoved", 0], ["mousePressed", 1], ["mouseReleased", 0]]) {
    await cdp(control, {
      surface: "chrome_sites",
      target_id: targetId,
      method: "Input.dispatchMouseEvent",
      params: { type, x, y, button: "left", buttons, clickCount: 1 },
    });
  }
}

// Une seule connexion CDP dure 15 s au plus : interroger par fenêtres courtes
// et rendre la main dès que la page signale un état final.
async function waitForAudio(control, targetId, timeoutMs) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const state = await evaluate(control, targetId, STATE_EXPRESSION);
    if (!state || !state.hasApp) throw new Error("La page a perdu son application de démo pendant la génération.");
    if (state.captcha) {
      const error = new Error("La page demande une vérification humaine (reCAPTCHA) : ouvrir le panneau Navigateur intégré, cocher le défi dans la page Text-to-Speech Demo, puis relancer. Aucun défi n'est automatisé.");
      error.code = "HUMAN_VERIFICATION_REQUIRED";
      throw error;
    }
    if (state.error) throw new Error(`La page signale une erreur : ${state.error}`);
    if (state.audioState === "finished") return state;
    await evaluate(control, targetId, `new Promise((resolve) => setTimeout(() => resolve(true), ${POLL_WINDOW_MS}))`, { awaitPromise: true });
  }
  throw new Error(`Aucun audio terminé après ${Math.round(timeoutMs / 1000)} s; état incertain, relire la page avant de relancer.`);
}

function normalize(text) {
  return String(text ?? "").replace(/\s+/g, " ").trim();
}

export async function main(argv) {
  const options = parseArgs(argv);
  const control = options.control ?? DEFAULT_CONTROL;
  const text = (await readFile(options.text, "utf8")).replace(/\r\n/g, "\n");
  const style = options.style ? String(options.style).trim() : "";
  validateFields({ text, style });

  const targetId = await resolveTarget(control, options.target);
  const state = await evaluate(control, targetId, STATE_EXPRESSION);
  if (!state?.hasApp) {
    throw new Error("La page cible n'expose pas l'application de démo Text-to-Speech. Ouvrir https://cloud.google.com/text-to-speech dans le navigateur CEF.");
  }
  if (state.captcha) {
    const error = new Error("La page demande une vérification humaine (reCAPTCHA) : ouvrir le panneau Navigateur intégré, cocher le défi dans la page Text-to-Speech Demo, puis relancer. Aucun défi n'est automatisé.");
    error.code = "HUMAN_VERIFICATION_REQUIRED";
    throw error;
  }

  if (options.dryRun) {
    return {
      dryRun: true,
      targetId,
      page: { url: state.url, title: state.title },
      current: { model: state.model, voice: state.voice, language: state.language, audioState: state.audioState },
      plan: {
        textBytes: Buffer.byteLength(text, "utf8"),
        styleBytes: Buffer.byteLength(style, "utf8"),
        model: options.model ?? state.model,
        language: options.language ?? state.language,
        voice: options.voice ?? state.voice,
        output: path.resolve(options.output),
      },
    };
  }

  if (!options.captureOnly) {
    const applied = await evaluate(control, targetId, selectionScript({
      text,
      style: style || null,
      model: options.model ?? null,
      language: options.language ?? null,
      voice: options.voice ?? null,
    }));
    if (!applied?.ok) throw new Error(applied?.reason ? `Sélection impossible : ${applied.reason}` : "Sélection impossible dans la page.");
    if (normalize(applied.text) !== normalize(text)) {
      throw new Error("La page n'a pas repris le texte demandé; refus avant envoi.");
    }

    const button = await evaluate(control, targetId, speakButtonScript());
    if (!button?.ok) throw new Error(button?.reason ?? "Bouton SPEAK IT introuvable.");
    if (button.disabled) throw new Error("Le bouton SPEAK IT est désactivé (génération en cours ou contrôles verrouillés).");
    await dispatchClick(control, targetId, button.x, button.y);
  }

  const timeoutMs = Number(options.timeoutSeconds ?? DEFAULT_TIMEOUT_SECONDS) * 1000;
  const finished = await waitForAudio(control, targetId, timeoutMs);
  const source = await evaluate(control, targetId, "(() => { const a = document.querySelector('ts-app').__data.audio; return a && a.content ? (a.content.src || '') : ''; })()");
  const audio = decodeAudioDataUrl(source);
  const format = readWavHeader(audio);

  await mkdir(path.dirname(path.resolve(options.output)), { recursive: true });
  await writeFile(options.output, audio);

  const sent = finished.request ? JSON.parse(finished.request) : null;
  if (sent && normalize(sent.input?.text) !== normalize(text)) {
    throw new Error("Le texte réellement envoyé par la page diffère du texte demandé; le fichier est écrit mais ne doit pas être retenu.");
  }

  return {
    output: path.resolve(options.output),
    transport: "cef-demo",
    model: sent?.voice?.modelName ?? finished.model,
    voice: sent?.voice?.name ?? finished.voice,
    languageCode: sent?.voice?.languageCode ?? null,
    style: sent?.input?.prompt ?? (style || null),
    textCharacters: text.trim().length,
    characters: text.trim().length,
    bytes: audio.length,
    durationSeconds: format.durationSeconds,
    sampleRate: format.sampleRate,
    channels: format.channels,
    bitsPerSample: format.bitsPerSample,
    sha256: createHash("sha256").update(audio).digest("hex"),
    wordCues: false,
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main(process.argv.slice(2))
    .then((report) => process.stdout.write(`${JSON.stringify(report, null, 2)}\n`))
    .catch((error) => {
      process.stderr.write(`${error.code ? `[${error.code}] ` : ""}${error.message}\n`);
      process.exitCode = 1;
    });
}
