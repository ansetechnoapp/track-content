import { mkdir, readFile, readdir, rename, rm, writeFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import path from "node:path";

export class VectorizePersistenceError extends Error {
  constructor(action, filePath, cause, code = "VECTORIZE_STORAGE_IO") {
    const fileName = path.basename(filePath);
    const detail = cause?.code ? ` (${cause.code})` : "";
    const message = code === "VECTORIZE_JSON_CORRUPT"
      ? `Le fichier Vectorize « ${fileName} » contient un JSON invalide.`
      : `${action} du fichier Vectorize « ${fileName} » impossible${detail}.`;
    super(message, { cause });
    this.name = "VectorizePersistenceError";
    this.code = code;
    this.path = filePath;
    this.causeCode = cause?.code || "";
  }
}

export function createVectorizeJsonStore({ fsApi = { mkdir, readFile, readdir, rename, rm, writeFile }, idFactory = randomUUID } = {}) {
  const writeQueues = new Map();

  async function writeJson(filePath, value, { space = 0 } = {}) {
    let serialized;
    try {
      serialized = JSON.stringify(value, null, space);
      if (typeof serialized !== "string") throw new TypeError("La valeur n’est pas sérialisable en JSON.");
    } catch (cause) {
      throw new VectorizePersistenceError("Sérialisation", filePath, cause, "VECTORIZE_JSON_SERIALIZATION");
    }

    const snapshot = `${serialized}\n`;
    const previous = writeQueues.get(filePath) || Promise.resolve();
    const operation = previous.catch(() => undefined).then(async () => {
      const temporary = `${filePath}.${idFactory()}.pending`;
      try {
        await fsApi.mkdir(path.dirname(filePath), { recursive: true });
        await fsApi.writeFile(temporary, snapshot, { flag: "wx" });
        await fsApi.rename(temporary, filePath);
      } catch (cause) {
        await fsApi.rm(temporary, { force: true }).catch(() => undefined);
        throw new VectorizePersistenceError("Écriture", filePath, cause);
      }
    });
    writeQueues.set(filePath, operation);
    try {
      await operation;
    } finally {
      if (writeQueues.get(filePath) === operation) writeQueues.delete(filePath);
    }
  }

  async function readJson(filePath) {
    let serialized;
    try {
      serialized = await fsApi.readFile(filePath, "utf8");
    } catch (cause) {
      if (cause?.code === "ENOENT") return { found: false, value: undefined };
      throw new VectorizePersistenceError("Lecture", filePath, cause);
    }

    try {
      return { found: true, value: JSON.parse(serialized) };
    } catch (cause) {
      if (cause instanceof SyntaxError) {
        throw new VectorizePersistenceError("Lecture", filePath, cause, "VECTORIZE_JSON_CORRUPT");
      }
      throw new VectorizePersistenceError("Lecture", filePath, cause);
    }
  }

  async function readDirectory(directoryPath, options) {
    try {
      return await fsApi.readdir(directoryPath, options);
    } catch (cause) {
      if (cause?.code === "ENOENT") return [];
      throw new VectorizePersistenceError("Lecture du dossier", directoryPath, cause);
    }
  }

  return { readDirectory, readJson, writeJson };
}
