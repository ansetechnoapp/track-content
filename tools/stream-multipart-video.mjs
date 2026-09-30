import { createWriteStream } from "node:fs";
import { finished } from "node:stream/promises";
import { Readable } from "node:stream";
import path from "node:path";

function httpError(message, status) {
  return Object.assign(new Error(message), { status });
}

function parameter(header, name) {
  const match = header.match(new RegExp(`(?:^|;)\\s*${name}=(?:"((?:\\\\.|[^"])*)"|([^;]*))`, "i"));
  return (match?.[1] ?? match?.[2] ?? "").replaceAll('\\"', '"').trim();
}

function isVideo(upload) {
  return upload && (
    String(upload.type || "").startsWith("video/")
    || /\.(mp4|mov|m4v|avi|mkv|webm|mpeg|mpg|wmv|ts)$/i.test(String(upload.name || ""))
  );
}

/** Stream a browser multipart upload to disk, retaining only small metadata fields in memory. */
export async function readVideoMultipart(request, directory, {
  maxFileBytes = 250 * 1024 * 1024,
  maxRequestBytes = maxFileBytes + 16 * 1024 * 1024,
  maxFieldBytes = 32 * 1024,
  maxHeaderBytes = 16 * 1024,
} = {}) {
  const contentType = request.headers.get("content-type") || "";
  const boundary = parameter(contentType, "boundary");
  if (!/^multipart\/form-data\s*;/i.test(contentType) || !boundary || boundary.length > 200 || /[\r\n]/.test(boundary)) {
    throw httpError("Le formulaire vidéo multipart est invalide.", 400);
  }
  if (!request.body) throw httpError("Le formulaire vidéo est vide.", 400);

  const opening = Buffer.from(`--${boundary}\r\n`, "ascii");
  const delimiter = Buffer.from(`\r\n--${boundary}`, "ascii");
  const headerEnd = Buffer.from("\r\n\r\n");
  const suffixEnd = Buffer.from("--");
  const suffixPart = Buffer.from("\r\n");
  const fields = {};
  const uploadPath = path.join(directory, "source-video");
  let upload = null;
  let fileStream = null;
  let fileBytes = 0;
  let requestBytes = 0;
  let current = null;
  let state = "opening";
  let buffer = Buffer.alloc(0);

  const writePartData = async (chunk) => {
    if (!chunk.length) return;
    if (current.file) {
      fileBytes += chunk.length;
      if (fileBytes > maxFileBytes) throw httpError("La vidéo dépasse la taille maximale autorisée.", 413);
      if (!fileStream.write(chunk)) await new Promise((resolve, reject) => {
        fileStream.once("drain", resolve);
        fileStream.once("error", reject);
      });
    } else {
      current.bytes += chunk.length;
      if (current.bytes > maxFieldBytes) throw httpError("Les champs du formulaire vidéo dépassent la taille autorisée.", 413);
      current.chunks.push(Buffer.from(chunk));
    }
  };

  const finishPart = async () => {
    if (!current) return;
    if (current.file) {
      fileStream.end();
      await finished(fileStream);
      upload = { path: uploadPath, name: current.filename, type: current.contentType, size: fileBytes };
      fileStream = null;
    } else if (!Object.hasOwn(fields, current.name)) {
      fields[current.name] = Buffer.concat(current.chunks, current.bytes).toString("utf8");
    }
    current = null;
  };

  try {
    for await (const sourceChunk of Readable.fromWeb(request.body)) {
      const chunk = Buffer.isBuffer(sourceChunk) ? sourceChunk : Buffer.from(sourceChunk);
      requestBytes += chunk.length;
      if (requestBytes > maxRequestBytes) throw httpError("La requête vidéo dépasse la taille maximale autorisée.", 413);
      buffer = buffer.length ? Buffer.concat([buffer, chunk]) : chunk;

      while (true) {
        if (state === "opening") {
          if (buffer.length < opening.length) break;
          if (!buffer.subarray(0, opening.length).equals(opening)) throw httpError("Le formulaire vidéo ne commence pas par sa frontière multipart.", 400);
          buffer = buffer.subarray(opening.length);
          state = "headers";
        } else if (state === "headers") {
          const end = buffer.indexOf(headerEnd);
          if (end < 0) {
            if (buffer.length > maxHeaderBytes) throw httpError("Les entêtes multipart dépassent la taille autorisée.", 413);
            break;
          }
          if (end > maxHeaderBytes) throw httpError("Les entêtes multipart dépassent la taille autorisée.", 413);
          const headers = buffer.subarray(0, end).toString("latin1");
          buffer = buffer.subarray(end + headerEnd.length);
          const disposition = headers.split(/\r?\n/).find((line) => /^content-disposition:/i.test(line)) || "";
          const name = parameter(disposition, "name");
          const filename = parameter(disposition, "filename");
          if (!name) throw httpError("Un champ multipart n’a pas de nom.", 400);
          const isFilePart = Boolean(filename);
          if (isFilePart && (name !== "video" || upload || fileStream)) throw httpError("Le formulaire doit contenir un seul fichier dans le champ video.", 400);
          current = {
            name,
            filename,
            contentType: headers.match(/^content-type:\s*([^\r\n]+)/im)?.[1]?.trim() || "application/octet-stream",
            file: isFilePart,
            chunks: [],
            bytes: 0,
          };
          if (isFilePart) fileStream = createWriteStream(uploadPath, { flags: "wx" });
          state = "body";
        } else if (state === "body") {
          const marker = buffer.indexOf(delimiter);
          if (marker >= 0) {
            const suffixOffset = marker + delimiter.length;
            if (buffer.length < suffixOffset + 2) {
              if (marker > 0) {
                await writePartData(buffer.subarray(0, marker));
                buffer = buffer.subarray(marker);
              }
              break;
            }
            const suffix = buffer.subarray(suffixOffset, suffixOffset + 2);
            if (!suffix.equals(suffixEnd) && !suffix.equals(suffixPart)) {
              await writePartData(buffer.subarray(0, marker + 1));
              buffer = buffer.subarray(marker + 1);
              continue;
            }
            await writePartData(buffer.subarray(0, marker));
            buffer = buffer.subarray(marker + delimiter.length);
            await finishPart();
            state = "boundary-suffix";
          } else {
            const safeBytes = buffer.length - delimiter.length + 1;
            if (safeBytes <= 0) break;
            await writePartData(buffer.subarray(0, safeBytes));
            buffer = buffer.subarray(safeBytes);
            break;
          }
        } else if (state === "boundary-suffix") {
          if (buffer.length < 2) break;
          if (buffer.subarray(0, 2).equals(suffixEnd)) {
            buffer = buffer.subarray(2);
            state = "complete";
            break;
          }
          if (!buffer.subarray(0, 2).equals(suffixPart)) throw httpError("Frontière multipart invalide après un champ.", 400);
          buffer = buffer.subarray(2);
          state = "headers";
        } else {
          break;
        }
      }
      if (state === "complete") break;
    }

    if (state !== "complete") throw httpError("Le formulaire vidéo s’est terminé avant sa frontière finale.", 400);
    if (!upload) throw httpError("Sélectionnez une vidéo locale.", 400);
    if (!isVideo(upload)) throw httpError("Le fichier sélectionné n’est pas une vidéo.", 400);
    return { fields, upload };
  } catch (error) {
    if (fileStream) {
      fileStream.destroy();
      await finished(fileStream).catch(() => undefined);
    }
    throw error;
  }
}
