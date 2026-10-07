import { createHash, timingSafeEqual } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";

const OWNER_HASH_FILE = ".owner-sha256";

export function speechJobOwnerKey(owner) {
  const normalized = String(owner || "").trim();
  return normalized ? createHash("sha256").update(normalized).digest("hex") : "";
}

export async function bindSpeechJobOwner(directory, owner) {
  const ownerKey = speechJobOwnerKey(owner);
  if (!ownerKey) throw new Error("Utilisateur requis pour créer un résultat vocal.");
  await writeFile(path.join(directory, OWNER_HASH_FILE), `${ownerKey}\n`, { flag: "wx" });
}

export async function speechJobBelongsTo(directory, owner) {
  const expected = speechJobOwnerKey(owner);
  if (!expected) return false;
  let stored = "";
  try {
    stored = (await readFile(path.join(directory, OWNER_HASH_FILE), "utf8")).trim();
  } catch {
    return false;
  }
  if (!/^[a-f0-9]{64}$/.test(stored)) return false;
  return timingSafeEqual(Buffer.from(stored, "hex"), Buffer.from(expected, "hex"));
}
