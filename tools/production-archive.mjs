// Uncompressed ZIP: media are already compressed. Portable, no new dependency.
export function crc32(bytes) {
  let crc = 0xffffffff;
  for (const byte of bytes) {
    crc ^= byte;
    for (let i = 0; i < 8; i++) crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
  }
  return (crc ^ 0xffffffff) >>> 0;
}
export function safeEntry(name) {
  if (
    !name ||
    name.length > 220 ||
    name.includes("\\") ||
    name.startsWith("/") ||
    name.split("/").some((s) => !s || s === "." || s === "..") ||
    name.includes(":") ||
    [...name].some((c) => c.charCodeAt(0) < 32)
  )
    throw new Error("Nom de fichier d’archive invalide.");
  return name;
}
export function writeZip(entries) {
  const parts = [],
    central = [];
  let offset = 0;
  for (const [name, value] of entries) {
    const n = Buffer.from(safeEntry(name)),
      data = Buffer.from(value),
      crc = crc32(data);
    const h = Buffer.alloc(30);
    h.writeUInt32LE(0x04034b50);
    h.writeUInt16LE(20, 4);
    h.writeUInt16LE(0x800, 6);
    h.writeUInt32LE(crc, 14);
    h.writeUInt32LE(data.length, 18);
    h.writeUInt32LE(data.length, 22);
    h.writeUInt16LE(n.length, 26);
    parts.push(h, n, data);
    const c = Buffer.alloc(46);
    c.writeUInt32LE(0x02014b50);
    c.writeUInt16LE(20, 4);
    c.writeUInt16LE(20, 6);
    c.writeUInt16LE(0x800, 8);
    c.writeUInt32LE(crc, 16);
    c.writeUInt32LE(data.length, 20);
    c.writeUInt32LE(data.length, 24);
    c.writeUInt16LE(n.length, 28);
    c.writeUInt32LE(offset, 42);
    central.push(c, n);
    offset += h.length + n.length + data.length;
  }
  const directory = Buffer.concat(central),
    end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...parts, directory, end]);
}
export function readZip(buffer) {
  const files = new Map();
  let pos = 0,
    total = 0;
  while (pos + 30 <= buffer.length && buffer.readUInt32LE(pos) === 0x04034b50) {
    if (files.size >= 1000)
      throw new Error("Trop de fichiers dans la sauvegarde.");
    const flags = buffer.readUInt16LE(pos + 6),
      method = buffer.readUInt16LE(pos + 8),
      crc = buffer.readUInt32LE(pos + 14),
      size = buffer.readUInt32LE(pos + 18),
      unpacked = buffer.readUInt32LE(pos + 22),
      n = buffer.readUInt16LE(pos + 26),
      extra = buffer.readUInt16LE(pos + 28);
    if (method !== 0 || (flags & ~0x800) !== 0 || size !== unpacked)
      throw new Error(
        "Utilise une sauvegarde ZIP créée par cette interface (format sans compression).",
      );
    const start = pos + 30 + n + extra,
      end = start + size;
    total += size;
    if (end > buffer.length || total > 512 * 1024 * 1024)
      throw new Error("Sauvegarde tronquée ou trop volumineuse.");
    const name = safeEntry(
        buffer.subarray(pos + 30, pos + 30 + n).toString("utf8"),
      ),
      data = buffer.subarray(start, end);
    if (files.has(name) || crc32(data) !== crc)
      throw new Error("Sauvegarde corrompue ou fichier dupliqué.");
    files.set(name, data);
    pos = end;
  }
  if (
    !files.size ||
    pos + 4 > buffer.length ||
    buffer.readUInt32LE(pos) !== 0x02014b50
  )
    throw new Error("Archive invalide.");
  const footer = buffer.length - 22;
  if (
    footer < pos ||
    buffer.readUInt32LE(footer) !== 0x06054b50 ||
    buffer.readUInt32LE(footer + 16) !== pos ||
    buffer.readUInt32LE(footer + 12) !== footer - pos ||
    buffer.readUInt16LE(footer + 10) !== files.size ||
    buffer.readUInt16LE(footer + 20) !== 0
  )
    throw new Error("Fin d’archive invalide ou tronquée.");
  return files;
}
