import { createHash } from "node:crypto";
import { countTtsWords } from "./tts-text-audit.mjs";

const SPEAKER_MARKER = /^\[VOIX\s*([12])\s*:\s*([^\]]+)\]\s*(.*)$/iu;
const SOURCE_MARKERS = /\[\s*S\d+(?:\s*,\s*S\d+)*\s*\]/giu;
const INDEX_MARKERS = /\[(?:INDICE|RETOUR\s+INDICE)\s+\d+\s*:[^\]]*\]/giu;

export function auditNarrationText(text) {
  const normalized = String(text ?? "");
  return {
    characterCount: [...normalized].length,
    wordCount: countTtsWords(normalized),
    paragraphCount: normalized.split(/\n+/u).filter((paragraph) => paragraph.trim()).length,
    textHash: createHash("sha256").update(normalized, "utf8").digest("hex"),
  };
}

function cleanSpokenLine(line) {
  return line
    .replace(SOURCE_MARKERS, " ")
    .replace(INDEX_MARKERS, " ")
    .replace(/\s+/gu, " ")
    .trim();
}

export function parseDuoNarration(sourceText) {
  const lines = String(sourceText ?? "").replace(/\r\n/gu, "\n").split("\n");
  const turns = [];
  let inNarration = false;
  let speakerNumber = 0;
  let currentTurn = null;

  for (let index = 0; index < lines.length; index += 1) {
    const rawLine = lines[index].trim();
    if (!inNarration) {
      if (/^Prologue\s*:/iu.test(rawLine)) inNarration = true;
      continue;
    }
    if (/^(?:Registre visuel des indices|Notes de vérification avant enregistrement)\b/iu.test(rawLine)) break;
    if (!rawLine) continue;
    if (/^(?:Prologue|Chapitre\s+\d+|Épilogue)\s*:/iu.test(rawLine) || /^Fin du dossier\.?$/iu.test(rawLine)) {
      speakerNumber = 0;
      currentTurn = null;
      continue;
    }

    const marker = rawLine.match(SPEAKER_MARKER);
    let spokenLine = rawLine;
    if (marker) {
      speakerNumber = Number(marker[1]);
      spokenLine = marker[3];
      currentTurn = {
        speakerNumber,
        speakerLabel: marker[2].trim(),
        sourceLine: index + 1,
        lines: [],
      };
      turns.push(currentTurn);
    }

    const text = cleanSpokenLine(spokenLine);
    if (!text) continue;
    if (!speakerNumber || !currentTurn) {
      throw new Error(`Texte parlé sans marqueur de voix à la ligne ${index + 1}.`);
    }
    currentTurn.lines.push(text);
  }

  if (!inNarration) throw new Error("Le script ne contient pas de section « Prologue ». ");
  const spokenTurns = turns
    .map((turn) => ({
      speakerNumber: turn.speakerNumber,
      speakerLabel: turn.speakerLabel,
      sourceLine: turn.sourceLine,
      text: turn.lines.join(" ").replace(/\s+/gu, " ").trim(),
    }))
    .filter((turn) => turn.text.length > 0);
  if (!spokenTurns.length || spokenTurns.some((turn) => !countTtsWords(turn.text))) {
    throw new Error("Le script ne contient aucune réplique vocale exploitable.");
  }

  const roleTexts = Object.fromEntries([1, 2].map((speaker) => [
    speaker,
    spokenTurns.filter((turn) => turn.speakerNumber === speaker).map((turn) => turn.text).join("\n\n"),
  ]));
  if ([1, 2].some((speaker) => !roleTexts[speaker])) {
    throw new Error("Le script doit contenir des répliques pour les deux voix.");
  }
  const spokenText = spokenTurns.map((turn) => turn.text).join("\n\n");
  const audit = auditNarrationText(spokenText);
  const roleWordCounts = Object.fromEntries([1, 2].map((speaker) => [
    speaker,
    spokenTurns.filter((turn) => turn.speakerNumber === speaker).reduce((total, turn) => total + countTtsWords(turn.text), 0),
  ]));
  for (const speaker of [1, 2]) {
    if (countTtsWords(roleTexts[speaker]) !== roleWordCounts[speaker]) {
      throw new Error(`L’audit des mots de la voix ${speaker} est incohérent.`);
    }
  }
  return { turns: spokenTurns, roleTexts, roleWordCounts, spokenText, audit };
}

export function formatSrtTimestamp(milliseconds) {
  const safe = Math.max(0, Math.round(milliseconds));
  const hours = Math.floor(safe / 3_600_000);
  const minutes = Math.floor((safe % 3_600_000) / 60_000);
  const seconds = Math.floor((safe % 60_000) / 1_000);
  const millis = safe % 1_000;
  return `${String(hours).padStart(2, "0")}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")},${String(millis).padStart(3, "0")}`;
}

export function wordCuesToSrt(cues) {
  return `${cues.map((cue, index) => {
    const start = Math.floor(cue.startUs / 1_000);
    const end = Math.max(start + 1, Math.ceil((cue.startUs + cue.durationUs) / 1_000));
    return `${index + 1}\n${formatSrtTimestamp(start)} --> ${formatSrtTimestamp(end)}\n${cue.text}\n`;
  }).join("\n")}\n`;
}

export function turnsToSrt(turns) {
  return `${turns.map((turn, index) => {
    const start = Math.floor(turn.startSeconds * 1_000);
    const end = Math.max(start + 1, Math.ceil(turn.endSeconds * 1_000));
    return `${index + 1}\n${formatSrtTimestamp(start)} --> ${formatSrtTimestamp(end)}\n[${turn.speakerLabel}] ${turn.text}\n`;
  }).join("\n")}\n`;
}
