#!/usr/bin/env node

// Mode API du skill google-gemini-tts. Produit un WAV autonome, sans repères
// mot par mot : ce parcours ne passe pas par l'audit de native-tts-runner.mjs.

import { createHash } from "node:crypto";
import { execFile } from "node:child_process";
import { readFile, writeFile, mkdir } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";

const ENDPOINT = "https://generativelanguage.googleapis.com/v1beta/interactions";
const DEFAULT_MODEL = "gemini-3.8-flash-tts";
const DEFAULT_SAMPLE_RATE = 24_000;
const DEFAULT_MAX_CHARS_PER_CHUNK = 6_000;
const MAX_INPUT_BYTES = 512 * 1024;
const MAX_RESPONSE_BYTES = 64 * 1024 * 1024;
const REQUEST_TIMEOUT_MS = 5 * 60 * 1000;
const execFileAsync = promisify(execFile);
const WINDOWS_USER_API_KEY_SCRIPT = "[Environment]::GetEnvironmentVariable('GEMINI_API_KEY', 'User')";

const OPTIONS = {
  "--input": "input",
  "--input-sha256": "inputSha256",
  "--output": "output",
  "--voice": "voice",
  "--model": "model",
  "--style": "style",
  "--max-chars-per-chunk": "maxCharsPerChunk",
  "--user-authorization": "authorization",
  "--dry-run": "dryRun",
};

const AUTHORIZATIONS = new Set(["demande-explicite", "permission-explicite"]);
const REQUIRED_FLAGS = {
  input: "--input",
  output: "--output",
  voice: "--voice",
  authorization: "--user-authorization",
};

function parseArgs(argv) {
  const values = {};
  for (let index = 0; index < argv.length; index += 1) {
    const token = argv[index];
    const key = OPTIONS[token];
    if (!key) throw new Error(`Option inconnue : ${token}. Options : ${Object.keys(OPTIONS).join(", ")}.`);
    if (key === "dryRun") {
      // Le registre d'agent ne sait émettre que `--dry-run <valeur>` ; la forme courte reste acceptée en terminal.
      const next = argv[index + 1];
      if (next === "true" || next === "false") {
        values.dryRun = next === "true";
        index += 1;
      } else {
        values.dryRun = true;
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
    throw new Error("--user-authorization doit être demande-explicite ou permission-explicite : le free tier autorise Google à entraîner ses modèles sur le texte soumis.");
  }
  return values;
}

// Privilégie les fins de phrase puis les espaces sans dépasser le plafond ;
// le style et le timbre sont redéclarés à chaque requête.
export function chunkSpeechText(text, maxCharsPerChunk) {
  const source = text.replace(/\r\n/g, "\n").trim();
  if (!source) throw new Error("Le texte de narration est vide.");
  if (!Number.isInteger(maxCharsPerChunk) || maxCharsPerChunk < 200 || maxCharsPerChunk > 20_000) {
    throw new Error("max-chars-per-chunk doit être un entier entre 200 et 20 000.");
  }
  const chunks = [];
  let rest = source;
  while (rest.length > maxCharsPerChunk) {
    const window = rest.slice(0, maxCharsPerChunk);
    const boundary = Math.max(
      window.lastIndexOf(". "),
      window.lastIndexOf("! "),
      window.lastIndexOf("? "),
      window.lastIndexOf("\n"),
    );
    const lastSpace = window.lastIndexOf(" ");
    let cut = boundary > maxCharsPerChunk * 0.4 ? boundary + 1 : lastSpace > 0 ? lastSpace + 1 : maxCharsPerChunk;
    // Ne pas scinder une paire de substituts UTF-16 lorsqu'un mot dépasse le plafond.
    if (cut < rest.length && cut > 0 && /[\uD800-\uDBFF]/.test(rest[cut - 1]) && /[\uDC00-\uDFFF]/.test(rest[cut])) cut -= 1;
    chunks.push(rest.slice(0, cut).trim());
    rest = rest.slice(cut).trim();
  }
  if (rest) chunks.push(rest);
  return chunks.filter(Boolean);
}

function readWav(pcm) {
  if (pcm.length < 44 || pcm.toString("latin1", 0, 4) !== "RIFF" || pcm.toString("latin1", 8, 12) !== "WAVE") {
    throw new Error(
      `Le bloc audio reçu n'est pas un WAV RIFF/WAVE (octets ${pcm.subarray(0, 12).toString("hex")}). `
      + "Le service a renvoyé un autre format que l'audio/wav demandé : aucun en-tête n'est ajouté par supposition.",
    );
  }
  let offset = 12;
  let format = null;
  let data = null;
  while (offset + 8 <= pcm.length) {
    const id = pcm.toString("latin1", offset, offset + 4);
    const size = pcm.readUInt32LE(offset + 4);
    const start = offset + 8;
    if (start + size > pcm.length) throw new Error(`En-tête WAV tronqué : sous-bloc ${id}.`);
    if (id === "fmt ") {
      format = {
        channels: pcm.readUInt16LE(start + 2),
        sampleRate: pcm.readUInt32LE(start + 4),
        bitsPerSample: pcm.readUInt16LE(start + 14),
      };
    } else if (id === "data") {
      data = pcm.subarray(start, start + size);
    }
    offset = start + size + (size % 2);
  }
  if (!format || !data) throw new Error("Le WAV reçu ne contient pas de sous-blocs fmt et data.");
  return { ...format, data };
}

function writeWav({ channels, sampleRate, bitsPerSample }, payload) {
  const header = Buffer.alloc(44);
  const byteRate = (sampleRate * channels * bitsPerSample) / 8;
  header.write("RIFF", 0, "latin1");
  header.writeUInt32LE(36 + payload.length, 4);
  header.write("WAVE", 8, "latin1");
  header.write("fmt ", 12, "latin1");
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(channels, 22);
  header.writeUInt32LE(sampleRate, 24);
  header.writeUInt32LE(byteRate, 28);
  header.writeUInt16LE((channels * bitsPerSample) / 8, 32);
  header.writeUInt16LE(bitsPerSample, 34);
  header.write("data", 36, "latin1");
  header.writeUInt32LE(payload.length, 40);
  return Buffer.concat([header, payload]);
}

function audioFromResponse(body) {
  const steps = Array.isArray(body?.steps) ? body.steps : [];
  const blocks = [];
  for (const step of steps) {
    if (step?.type !== "model_output") continue;
    for (const item of step.content ?? []) {
      if (item?.type === "audio" && typeof item.data === "string") blocks.push(item.data);
    }
  }
  if (!blocks.length) {
    const text = steps
      .flatMap((step) => (step?.content ?? []).map((item) => item?.text))
      .filter(Boolean)
      .join(" ");
    throw new Error(`Aucun audio dans la réponse du modèle.${text ? ` Texte reçu à la place : ${text.slice(0, 300)}` : ""}`);
  }
  return Buffer.from(blocks.join(""), "base64");
}

function redactSecret(message, secret) {
  return String(message).split(secret).join("[masqué]");
}

function buildRequest({ model, voice, style, text }) {
  const annotation = { type: "speech_metadata", style };
  const content = { type: "text", text };
  if (style) content.annotations = [annotation];
  return {
    model,
    input: [{ type: "user_input", content: [content] }],
    response_format: { type: "audio", mime_type: "audio/wav", sample_rate: DEFAULT_SAMPLE_RATE },
    generation_config: { speech_config: [{ voice }] },
  };
}

async function readWindowsUserApiKey() {
  try {
    const { stdout = "" } = await execFileAsync("powershell.exe", [
      "-NoLogo", "-NoProfile", "-NonInteractive", "-Command", WINDOWS_USER_API_KEY_SCRIPT,
    ], {
      encoding: "utf8",
      maxBuffer: 16 * 1024,
      timeout: 5_000,
      windowsHide: true,
    });
    return stdout.trim();
  } catch {
    // Le stderr et l'objet d'erreur du processus peuvent contenir des détails
    // système ; ne jamais les recopier dans les journaux du runner.
    throw new Error("Impossible de lire la variable utilisateur GEMINI_API_KEY sous Windows.");
  }
}

async function resolveApiKey({ env = process.env, platform = process.platform, readUserApiKey = readWindowsUserApiKey } = {}) {
  const processKey = env.GEMINI_API_KEY?.trim();
  if (processKey) return processKey;
  if (platform !== "win32") return "";
  return (await readUserApiKey())?.trim() ?? "";
}

async function synthesize(request, apiKey) {
  const signal = AbortSignal.timeout(REQUEST_TIMEOUT_MS);
  const response = await fetch(ENDPOINT, {
    method: "POST",
    headers: { "x-goog-api-key": apiKey, "content-type": "application/json" },
    body: JSON.stringify(request),
    signal,
  });
  const raw = await response.text();
  if (raw.length > MAX_RESPONSE_BYTES) throw new Error("La réponse du service dépasse 64 Mio.");
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch {
    throw new Error(`Réponse non JSON (${response.status}) : ${raw.slice(0, 400)}`);
  }
  if (!response.ok) {
    const detail = parsed?.error?.message ?? parsed?.error?.status ?? raw.slice(0, 400);
    throw new Error(`Le service a refusé la requête (${response.status}) : ${detail}`);
  }
  return parsed;
}

export async function main(argv, runtime = {}) {
  const options = parseArgs(argv);
  const source = await readFile(options.input);
  if (source.length > MAX_INPUT_BYTES) throw new Error("Le fichier de texte dépasse 512 Kio.");
  if (options.inputSha256) {
    if (!/^[a-f0-9]{64}$/i.test(options.inputSha256)) throw new Error("L’empreinte SHA-256 du texte est invalide.");
    const actual = createHash("sha256").update(source).digest("hex");
    if (actual !== options.inputSha256.toLowerCase()) throw new Error("Le texte a changé depuis le précontrôle. Relance la demande.");
  }
  const maxChars = Number(options.maxCharsPerChunk ?? DEFAULT_MAX_CHARS_PER_CHUNK);
  const chunks = chunkSpeechText(source.toString("utf8"), maxChars);
  const model = options.model ?? DEFAULT_MODEL;
  const style = (options.style ?? "").trim();

  if (options.dryRun) {
    return { dryRun: true, model, voice: options.voice, chunks: chunks.length, characters: chunks.map((c) => c.length) };
  }

  const apiKey = await resolveApiKey(runtime);
  if (!apiKey) throw new Error("GEMINI_API_KEY est absent de l'environnement. Crée une clé dans AI Studio sans moyen de paiement (free tier).");

  const payloads = [];
  let format = null;
  for (const [index, text] of chunks.entries()) {
    let wav;
    try {
      const body = await synthesize(buildRequest({ model, voice: options.voice, style, text }), apiKey);
      wav = readWav(audioFromResponse(body));
    } catch (error) {
      throw new Error(redactSecret(error?.message ?? error, apiKey));
    }
    if (format && (format.channels !== wav.channels || format.sampleRate !== wav.sampleRate || format.bitsPerSample !== wav.bitsPerSample)) {
      throw new Error(`Le morceau ${index + 1} change de format audio ; l'assemblage est impossible.`);
    }
    format ??= { channels: wav.channels, sampleRate: wav.sampleRate, bitsPerSample: wav.bitsPerSample };
    payloads.push(wav.data);
    process.stderr.write(`morceau ${index + 1}/${chunks.length}\n`);
  }

  const pcm = Buffer.concat(payloads);
  const audio = writeWav(format, pcm);
  await mkdir(path.dirname(path.resolve(options.output)), { recursive: true });
  await writeFile(options.output, audio);

  const seconds = pcm.length / ((format.channels * format.sampleRate * format.bitsPerSample) / 8);
  return {
    output: path.resolve(options.output),
    model,
    voice: options.voice,
    style: style || null,
    chunks: chunks.length,
    bytes: audio.length,
    durationSeconds: Number(seconds.toFixed(2)),
    sha256: createHash("sha256").update(audio).digest("hex"),
    wordCues: false,
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main(process.argv.slice(2))
    .then((report) => process.stdout.write(`${JSON.stringify(report, null, 2)}\n`))
    .catch((error) => {
      process.stderr.write(`${error.message}\n`);
      process.exitCode = 1;
    });
}
