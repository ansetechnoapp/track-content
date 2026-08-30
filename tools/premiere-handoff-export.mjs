import { pathToFileURL } from "node:url";

function number(value, fallback = 0) {
  const result = Number(value);
  return Number.isFinite(result) ? result : fallback;
}

function intervals(value) {
  return (Array.isArray(value) ? value : [])
    .map((item) => ({ start: Math.max(0, number(item?.start)), end: Math.max(0, number(item?.end)) }))
    .filter((item) => item.end > item.start)
    .sort((a, b) => a.start - b.start);
}

function xml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&apos;");
}

function frames(seconds, rate) {
  return Math.max(0, Math.round(number(seconds) * rate));
}

function timecode(frame, rate) {
  const total = Math.max(0, Math.round(frame));
  const second = Math.floor(total / rate);
  return `${String(Math.floor(second / 3600)).padStart(2, "0")}:${String(Math.floor(second / 60) % 60).padStart(2, "0")}:${String(second % 60).padStart(2, "0")}:${String(total % rate).padStart(2, "0")}`;
}

function rateXml(rate) {
  return `<rate><timebase>${rate}</timebase><ntsc>FALSE</ntsc></rate>`;
}

function fileXml({ fileId, sourcePath, sourceName, sourceDuration, rate, width, height }) {
  return `<file id="${xml(fileId)}">
  <name>${xml(sourceName)}</name>
  <pathurl>${xml(pathToFileURL(sourcePath).href)}</pathurl>
  ${rateXml(rate)}
  <duration>${frames(sourceDuration, rate)}</duration>
  <media>
    <video><samplecharacteristics>${rateXml(rate)}<width>${width}</width><height>${height}</height><anamorphic>FALSE</anamorphic><pixelaspectratio>square</pixelaspectratio><fielddominance>none</fielddominance></samplecharacteristics></video>
    <audio><samplecharacteristics><samplerate>48000</samplerate><channelcount>2</channelcount></samplecharacteristics></audio>
  </media>
</file>`;
}

export function buildPremiereXml({ sourcePath, sourceName, duration, keptSegments, rate = 30, width = 1080, height = 1920, sequenceName = "Track Content · passages conservés" }) {
  const safeRate = Math.max(1, Math.round(number(rate, 30)));
  const safeDuration = Math.max(0, number(duration));
  const kept = intervals(keptSegments);
  const sourceId = "file-1";
  let cursor = 0;
  const clips = kept.map((interval, index) => {
    const sourceIn = frames(interval.start, safeRate);
    const sourceOut = frames(interval.end, safeRate);
    const timelineStart = cursor;
    const timelineEnd = cursor + sourceOut - sourceIn;
    cursor = timelineEnd;
    return `<clipitem id="clipitem-${index + 1}">
  <name>${xml(`${String(index + 1).padStart(3, "0")} · ${sourceName}`)}</name>
  <duration>${sourceOut - sourceIn}</duration>
  ${rateXml(safeRate)}
  <start>${timelineStart}</start><end>${timelineEnd}</end><in>${sourceIn}</in><out>${sourceOut}</out>
  <file id="${sourceId}" />
</clipitem>`;
  }).join("\n");
  const file = fileXml({ fileId: sourceId, sourcePath, sourceName, sourceDuration: safeDuration, rate: safeRate, width, height });
  const track = `<track>\n${clips}\n</track>`;
  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE xmeml>
<xmeml version="5">
<sequence id="sequence-1">
  <name>${xml(sequenceName)}</name>
  <duration>${cursor}</duration>
  ${rateXml(safeRate)}
  <timecode>${rateXml(safeRate)}<string>00:00:00:00</string><frame>0</frame><displayformat>NDF</displayformat></timecode>
  <media>
    <video><format><samplecharacteristics>${rateXml(safeRate)}<width>${width}</width><height>${height}</height><anamorphic>FALSE</anamorphic><pixelaspectratio>square</pixelaspectratio><fielddominance>none</fielddominance></samplecharacteristics></format>${track}</video>
    <audio><track>${clips.replaceAll("<file id=\"${sourceId}\" />", `<file id="${sourceId}" />`)}</track></audio>
  </media>
</sequence>
${file}
</xmeml>
`;
}

export function buildPremiereEdl({ sourceName, keptSegments, rate = 30, title = "TRACK CONTENT" }) {
  const safeRate = Math.max(1, Math.round(number(rate, 30)));
  let cursor = 0;
  const lines = [`TITLE: ${title}`, `FCM: NON-DROP FRAME`, ""];
  intervals(keptSegments).forEach((interval, index) => {
    const sourceIn = frames(interval.start, safeRate);
    const sourceOut = frames(interval.end, safeRate);
    const duration = sourceOut - sourceIn;
    lines.push(`${String(index + 1).padStart(3, "0")}  AX       A/V     C        ${timecode(sourceIn, safeRate)} ${timecode(sourceOut, safeRate)} ${timecode(cursor, safeRate)} ${timecode(cursor + duration, safeRate)}`);
    lines.push(`* FROM CLIP NAME: ${sourceName}`);
    lines.push("");
    cursor += duration;
  });
  return `${lines.join("\n")}\n`;
}
