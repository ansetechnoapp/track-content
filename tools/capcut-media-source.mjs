import { open } from "node:fs/promises";
import { createReadStream } from "node:fs";
import { Transform } from "node:stream";

const CAPCUT_XOR_KEY = 0xd1;
const MEDIA_HEADER_BYTES = 64;

function isOnlineMaterialPath(filePath) {
  return /[/\\]onlineMaterial[/\\]/i.test(String(filePath || ""));
}

async function readMediaHeader(filePath) {
  const handle = await open(filePath, "r");
  try {
    const header = Buffer.alloc(MEDIA_HEADER_BYTES);
    const { bytesRead } = await handle.read(header, 0, MEDIA_HEADER_BYTES, 0);
    return header.subarray(0, bytesRead);
  } finally {
    await handle.close();
  }
}

export function looksLikeCapcutEncryptedHeader(header) {
  return header.length >= 8
    && header[0] === 0xd1 && header[1] === 0xd1 && header[2] === 0xd1
    && header[4] === 0xb7 && header[5] === 0xa5 && header[6] === 0xa8 && header[7] === 0xa1;
}

export async function capcutSourceEncodingChecked(filePath) {
  if (!isOnlineMaterialPath(filePath)) return "plain";
  try {
    return looksLikeCapcutEncryptedHeader(await readMediaHeader(filePath)) ? "capcut-xor-encrypted" : "plain";
  } catch {
    return "capcut-online-material";
  }
}

export function capcutMediaStream(filePath, encoding) {
  const stream = createReadStream(filePath);
  if (encoding !== "capcut-xor-encrypted") return stream;
  return stream.pipe(new Transform({
    transform(chunk, _encoding, callback) {
      for (let index = 0; index < chunk.length; index += 1) chunk[index] ^= CAPCUT_XOR_KEY;
      callback(null, chunk);
    },
  }));
}
