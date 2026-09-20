import { connect } from "node:net";
import path from "node:path";

/**
 * Client minimal du pipe de script Audacity (mod-script-pipe).
 *
 * Règle de sécurité du projet : les commandes envoyées au pipe sont
 * EXCLUSIVEMENT générées par la passerelle locale (tools/audacity-gateway.mjs).
 * Aucune chaîne libre provenant du navigateur ne transite par ce client :
 * les entrées externes sont toujours converties en arguments structurés
 * validés avant d'être sérialisés ici.
 *
 * Audacity 3.7.x et 4.x exposent deux pipes nommés Windows :
 * - ToSrvPipe   : le client écrit, Audacity lit.
 * - FromSrvPipe : Audacity écrit la réponse, le client lit.
 * Audacity 4 ajoute un suffixe de version ; les deux noms sont essayés.
 */

const TO_PIPE_CANDIDATES = ["ToSrvPipe", "ToSrvPipe-4", "ToSrvPipe-Audacity4"];
const FROM_PIPE_CANDIDATES = ["FromSrvPipe", "FromSrvPipe-4", "FromSrvPipe-Audacity4"];

const COMMAND_TIMEOUT_MS = Number.parseInt(process.env.TRACK_AUDACITY_TIMEOUT_MS || "30000", 10);
const MAX_RESPONSE_BYTES = 16 * 1024 * 1024;

function pipeRoot() {
  // mod-script-pipe crée les pipes dans le répertoire temporaire de
  // l'utilisateur sous Windows. La variable AUDACITY_PIPES_DIR permet un
  // test isolé sans instance Audacity réelle.
  return process.env.AUDACITY_PIPES_DIR || "\\\\.\\pipe\\";
}

let commandLock = Promise.resolve();

function withCommandLock(work) {
  const previous = commandLock;
  let release;
  const gate = new Promise((resolve) => { release = resolve; });
  commandLock = previous.then(() => gate);
  return previous.then(work).finally(release);
}

function connectPipe(pipePath, timeoutMs, label) {
  return new Promise((resolve, reject) => {
    const socket = connect(pipePath);
    let settled = false;
    const timer = setTimeout(() => {
      if (settled) return;
      settled = true;
      socket.destroy();
      reject(new Error(`Le pipe Audacity « ${label} » n'est pas joignable à temps.`));
    }, timeoutMs);
    socket.once("error", (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      socket.destroy();
      reject(error);
    });
    socket.connect(pipePath, () => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve(socket);
    });
  });
}

/**
 * Terminateur réel des réponses mod-script-pipe : la ligne
 * « BatchCommand finished: <statut> ». Exporté pour tests et pour
 * l'observation d'un flux en cours.
 */
export function audacityResponseComplete(data) {
  return /BatchCommand finished:/i.test(String(data || ""));
}

/**
 * Réponse complète du pipe de réponse. Le flux reste ouvert après chaque
 * commande : on coupe au terminateur ci-dessus, avec garde de taille et
 * filet de déconnexion.
 */
function readResponse(pipePath, timeoutMs) {
  return new Promise((resolve, reject) => {
    let settled = false;
    let data = "";
    let socket = null;
    let timer = null;
    const finish = (error, value) => {
      if (settled) return;
      settled = true;
      if (timer) clearTimeout(timer);
      try { socket?.destroy(); } catch { /* déjà fermé */ }
      if (error) reject(error);
      else resolve(value);
    };
    const timerValue = setTimeout(() => {
      finish(new Error(`Le pipe de réponse Audacity n'a pas terminé sa réponse à temps.`), undefined);
    }, timeoutMs);
    timer = timerValue;
    const socketPromise = connectPipe(pipePath, timeoutMs, path.basename(pipePath)).then((connected) => {
      socket = connected;
      socket.setEncoding("utf8");
      socket.on("data", (chunk) => {
        data = `${data}${chunk}`;
        if (data.length > MAX_RESPONSE_BYTES) {
          finish(new Error("La réponse Audacity dépasse la taille maximale tolérée."), undefined);
          return;
        }
        if (audacityResponseComplete(data)) finish(undefined, data);
      });
      socket.once("close", () => finish(undefined, data));
      socket.once("error", (error) => finish(error, undefined));
    }).catch((error) => finish(error, undefined));
    // Filet : si la promesse de connexion n'a pas encore résolu, timer s'applique.
    void socketPromise;
  });
}

/** Écrit la commande sérialisée puis ferme l'écriture. */
function writeCommand(pipePath, payload, timeoutMs) {
  return connectPipe(pipePath, timeoutMs, path.basename(pipePath)).then((socket) => new Promise((resolve, reject) => {
    const onError = (error) => reject(error);
    socket.once("error", onError);
    socket.end(payload, "utf8", () => {
      socket.removeListener("error", onError);
      socket.destroy();
      resolve();
    });
  }));
}

/**
 * Sérialise une commande Audacity structurée. Chaque valeur est validée puis
 * échappée ; rien d'autre qu'une liste blanche de commandes ne doit appeler
 * cette fonction.
 */
export function serializeAudacityCommand(name, parameters = {}) {
  const commandName = String(name || "").trim();
  if (!/^[A-Za-z][A-Za-z0-9_]*:$/.test(`${commandName}:`)) throw new Error(`Commande Audacity invalide : ${commandName}`);
  const parts = [`${commandName}:`];
  for (const [key, rawValue] of Object.entries(parameters)) {
    if (!/^[A-Za-z][A-Za-z0-9_]*$/.test(key)) throw new Error(`Paramètre Audacity invalide : ${key}`);
    const value = String(rawValue ?? "");
    if (value.includes("\n") || value.includes("\r")) throw new Error(`Le paramètre « ${key} » contient un caractère de contrôle interdit.`);
    parts.push(`${key}='${value.replaceAll("\\", "\\\\").replaceAll("'", "\\'")}'`);
  }
  return `${parts.join(" ")}\n`;
}

/**
 * Envoie une commande structurée à Audacity via le pipe et retourne la
 * réponse textuelle. Les paires de pipes sont essayées dans l'ordre ; la
 * première disponible est mémorisée pour les commandes suivantes. L'écriture
 * est strictement terminée avant d'ouvrir la lecture : une paire de pipes
 * mod-script-pipe ne supporte pas l'écriture et la lecture simultanées.
 */
export async function sendAudacityCommand(name, parameters = {}, options = {}) {
  const timeoutMs = Number.isFinite(options.timeoutMs) ? options.timeoutMs : COMMAND_TIMEOUT_MS;
  const payload = Buffer.from(serializeAudacityCommand(name, parameters), "utf8");
  return withCommandLock(async () => {
    const root = pipeRoot();
    const toCandidates = options.toPipe ? [options.toPipe] : TO_PIPE_CANDIDATES.map((candidate) => path.join(root, candidate));
    const fromCandidates = options.fromPipe ? [options.fromPipe] : FROM_PIPE_CANDIDATES.map((candidate) => path.join(root, candidate));
    let lastError = null;
    for (let index = 0; index < toCandidates.length; index += 1) {
      try {
        await writeCommand(toCandidates[index], payload, timeoutMs);
        const response = await readResponse(fromCandidates[index] ?? fromCandidates[0], timeoutMs);
        return { response: String(response || ""), toPipe: toCandidates[index], fromPipe: fromCandidates[index] ?? fromCandidates[0], toWritten: true };
      } catch (error) {
        lastError = error;
      }
    }
    throw new Error(
      `Audacity n'est pas joignable via le pipe de script. Vérifie que mod-script-pipe est activé (Préférences → Modules) et qu'Audacity est ouvert. ${lastError instanceof Error ? lastError.message : ""}`.trim(),
    );
  });
}

/** Test de disponibilité du pipe sans envoyer une commande métier. */
export async function probeAudacityPipe(options = {}) {
  try {
    await sendAudacityCommand("Help", {}, { ...options, timeoutMs: Math.min(6000, options.timeoutMs ?? 6000) });
    return true;
  } catch {
    return false;
  }
}
