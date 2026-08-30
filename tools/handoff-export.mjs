import { deflateRawSync } from "node:zlib";

function finiteNumber(value, fallback = 0) {
  const number = Number(value);
  return Number.isFinite(number) ? number : fallback;
}

function parseTimestamp(value) {
  const normalized = String(value || "").trim().replace(",", ".");
  const parts = normalized.split(":").map(Number);
  if (parts.some((part) => !Number.isFinite(part))) return null;
  if (parts.length === 2) return parts[0] * 60 + parts[1];
  if (parts.length === 3) return parts[0] * 3600 + parts[1] * 60 + parts[2];
  return null;
}

function formatTimestamp(seconds) {
  const totalMilliseconds = Math.max(0, Math.round(finiteNumber(seconds) * 1000));
  const milliseconds = totalMilliseconds % 1000;
  const totalSeconds = Math.floor(totalMilliseconds / 1000);
  const second = totalSeconds % 60;
  const totalMinutes = Math.floor(totalSeconds / 60);
  const minute = totalMinutes % 60;
  const hour = Math.floor(totalMinutes / 60);
  return `${String(hour).padStart(2, "0")}:${String(minute).padStart(2, "0")}:${String(second).padStart(2, "0")},${String(milliseconds).padStart(3, "0")}`;
}

function parseSubtitleCues(value) {
  const normalized = String(value || "").replace(/^\uFEFF/, "").replace(/\r/g, "");
  const blocks = normalized.split(/\n{2,}/);
  const cues = [];
  for (const block of blocks) {
    const lines = block.split("\n").map((line) => line.trimEnd());
    const timingIndex = lines.findIndex((line) => /\d{1,2}:\d{2}(?::\d{2})?[,.]\d{3}\s*-->\s*\d{1,2}:\d{2}(?::\d{2})?[,.]\d{3}/.test(line));
    if (timingIndex < 0) continue;
    const timing = lines[timingIndex].match(/(\d{1,2}:\d{2}(?::\d{2})?[,.]\d{3})\s*-->\s*(\d{1,2}:\d{2}(?::\d{2})?[,.]\d{3})/);
    if (!timing) continue;
    const start = parseTimestamp(timing[1]);
    const end = parseTimestamp(timing[2]);
    const text = lines.slice(timingIndex + 1).join("\n").trim();
    if (start === null || end === null || end <= start || !text) continue;
    cues.push({ start, end, text });
  }
  return cues.sort((a, b) => a.start - b.start || a.end - b.end);
}

function normalizeIntervals(intervals) {
  return (Array.isArray(intervals) ? intervals : [])
    .map((interval) => ({ start: Math.max(0, finiteNumber(interval?.start)), end: Math.max(0, finiteNumber(interval?.end)) }))
    .filter((interval) => interval.end > interval.start)
    .sort((a, b) => a.start - b.start || a.end - b.end);
}

function mapRangeToCompactTimeline(start, end, keptIntervals) {
  const mapped = [];
  let outputCursor = 0;
  for (const interval of normalizeIntervals(keptIntervals)) {
    const overlapStart = Math.max(start, interval.start);
    const overlapEnd = Math.min(end, interval.end);
    if (overlapEnd > overlapStart) {
      mapped.push({
        start: outputCursor + overlapStart - interval.start,
        end: outputCursor + overlapEnd - interval.start,
      });
    }
    outputCursor += interval.end - interval.start;
  }
  return mapped;
}

export function buildCompactSrt({ referenceContent = "", analysisSegments = [], keptSegments = [] } = {}) {
  const referenceCues = parseSubtitleCues(referenceContent);
  const sourceCues = referenceCues.length
    ? referenceCues
    : (Array.isArray(analysisSegments) ? analysisSegments : [])
      .filter((segment) => segment?.review === "keep" && String(segment?.text || "").trim())
      .map((segment) => ({ start: finiteNumber(segment.start), end: finiteNumber(segment.end), text: String(segment.text).trim() }));

  const compactCues = [];
  for (const cue of sourceCues) {
    for (const range of mapRangeToCompactTimeline(cue.start, cue.end, keptSegments)) {
      if (range.end - range.start < 0.08) continue;
      compactCues.push({ start: range.start, end: range.end, text: cue.text });
    }
  }
  return compactCues
    .sort((a, b) => a.start - b.start || a.end - b.end)
    .map((cue, index) => `${index + 1}\n${formatTimestamp(cue.start)} --> ${formatTimestamp(cue.end)}\n${cue.text}\n`)
    .join("\n");
}

export function buildHandoffReadme({ projectId, sourceName, files }) {
  return `# Pack de montage Track / Content

Projet : ${projectId}
Source : ${sourceName}

## Quel fichier utiliser ?

- **Kdenlive** : importez \`timeline-kdenlive.otio\` avec « Fichier → Importation OpenTimelineIO ». Cette version conserve les chemins locaux utilisés par le projet.
- **DaVinci Resolve, Premiere Pro 26.3+ ou Avid Media Composer 2025.6+** : essayez d’abord \`timeline.otioz\` si le logiciel accepte OTIOZ, sinon \`timeline.otio\`. Les effets et titres propres à chaque logiciel devront être recréés.
- **Premiere Pro 2023 et versions plus anciennes** : importez \`timeline-premiere.xml\` avec « Fichier → Importer ». Ce XML contient la séquence des passages conservés avec vidéo et audio. Si l’import XML échoue, essayez \`timeline.edl\` ; l’EDL est un secours plus limité.
- **Movavi, PowerDirector, VideoStudio, CapCut ou autre éditeur léger** : ouvrez \`preview.mp4\`, puis importez \`subtitles.srt\`. Le MP4 est un aperçu éditorial des passages conservés, pas le master final.

## Fichiers inclus

${files.map((file) => `- \`${file}\``).join("\n")}

Le fichier \`manifest.json\` décrit les profils d’échange et les limites de transfert. Le média source est inclus dans \`media/\` pour permettre le relink sur un autre ordinateur. Gardez ce dossier ensemble lorsque vous ouvrez la timeline portable.

Toutes les sorties sont locales et ne nécessitent aucun abonnement payant.
`;
}

function crc32(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function dosDateTime(date = new Date()) {
  const year = Math.max(1980, date.getFullYear());
  return {
    time: (date.getHours() << 11) | (date.getMinutes() << 5) | Math.floor(date.getSeconds() / 2),
    date: ((year - 1980) << 9) | ((date.getMonth() + 1) << 5) | date.getDate(),
  };
}

export function createZip(entries, { store = new Set() } = {}) {
  const localParts = [];
  const centralParts = [];
  let offset = 0;
  const stamp = dosDateTime();

  for (const entry of entries) {
    const name = String(entry.name || "").replaceAll("\\", "/").replace(/^\/+/, "");
    if (!name || name.includes("../")) throw new Error(`Nom de fichier ZIP invalide : ${name}`);
    const raw = Buffer.isBuffer(entry.data) ? entry.data : Buffer.from(entry.data || "");
    const shouldStore = store.has(name) || entry.compress === false;
    const compressed = shouldStore ? raw : deflateRawSync(raw, { level: 6 });
    const method = shouldStore || compressed.byteLength >= raw.byteLength ? 0 : 8;
    const payload = method === 0 ? raw : compressed;
    const nameBuffer = Buffer.from(name, "utf8");
    const checksum = crc32(raw);
    const local = Buffer.alloc(30 + nameBuffer.byteLength);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0, 6);
    local.writeUInt16LE(method, 8);
    local.writeUInt16LE(stamp.time, 10);
    local.writeUInt16LE(stamp.date, 12);
    local.writeUInt32LE(checksum, 14);
    local.writeUInt32LE(payload.byteLength, 18);
    local.writeUInt32LE(raw.byteLength, 22);
    local.writeUInt16LE(nameBuffer.byteLength, 26);
    local.writeUInt16LE(0, 28);
    nameBuffer.copy(local, 30);
    localParts.push(local, payload);

    const central = Buffer.alloc(46 + nameBuffer.byteLength);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(20, 4);
    central.writeUInt16LE(20, 6);
    central.writeUInt16LE(0, 8);
    central.writeUInt16LE(method, 10);
    central.writeUInt16LE(stamp.time, 12);
    central.writeUInt16LE(stamp.date, 14);
    central.writeUInt32LE(checksum, 16);
    central.writeUInt32LE(payload.byteLength, 20);
    central.writeUInt32LE(raw.byteLength, 24);
    central.writeUInt16LE(nameBuffer.byteLength, 28);
    central.writeUInt16LE(0, 30);
    central.writeUInt16LE(0, 32);
    central.writeUInt16LE(0, 34);
    central.writeUInt16LE(0, 36);
    central.writeUInt32LE(0, 38);
    central.writeUInt32LE(offset, 42);
    nameBuffer.copy(central, 46);
    centralParts.push(central);
    offset += local.byteLength + payload.byteLength;
  }

  const centralDirectory = Buffer.concat(centralParts);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(0, 4);
  end.writeUInt16LE(0, 6);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(centralDirectory.byteLength, 12);
  end.writeUInt32LE(offset, 16);
  end.writeUInt16LE(0, 20);
  return Buffer.concat([...localParts, centralDirectory, end]);
}
