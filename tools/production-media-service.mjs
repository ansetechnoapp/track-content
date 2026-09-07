import { mkdir, readFile, writeFile, rename, stat } from "node:fs/promises";
import { createReadStream } from "node:fs";
import { createHash, randomUUID } from "node:crypto";
import path from "node:path";
import { fileURLToPath } from "node:url";
import ffmpeg from "ffmpeg-static";
import { runLocalCommand } from "./local-process.mjs";
import { writeZip, readZip } from "./production-archive.mjs";

const ROOT = path.resolve(
  fileURLToPath(new URL("../work/production-media", import.meta.url)),
);
const PUBLIC = path.resolve(
  fileURLToPath(new URL("../public", import.meta.url)),
);
const MAX = 256 * 1024 * 1024,
  MAX_ARCHIVE = 512 * 1024 * 1024;
let busy = false;
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
function id(value) {
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]{0,149}$/.test(value || ""))
    throw new Error("Identifiant invalide.");
  return value;
}
function capcutLinkInvariantError(project) {
  if (!project || typeof project !== "object" || Array.isArray(project)) return null;
  const links = project.capcutDrafts;
  if (links !== undefined && !Array.isArray(links)) return "Les liaisons CapCut doivent être une liste.";
  if (Array.isArray(links) && links.length > 1) return "Un projet Studio ne peut être lié qu’à un seul projet CapCut.";
  const link = Array.isArray(links) && links.length ? links[0] : null;
  if (link !== null) {
    if (!link || typeof link !== "object" || Array.isArray(link)) return "La liaison CapCut est invalide.";
    const draftId = typeof link.draftId === "string" ? link.draftId.trim() : "";
    const label = typeof link.label === "string" ? link.label : "";
    if (!draftId) return "Une liaison CapCut doit contenir un draftId.";
    if (!label) return "Une liaison CapCut doit contenir le titre exact du projet CapCut.";
    if (typeof project.title !== "string" || label !== project.title) return "Le titre du projet Studio doit être exactement identique au titre du projet CapCut lié.";
  }
  const comparison = project.comparison && typeof project.comparison === "object" && !Array.isArray(project.comparison)
    ? project.comparison
    : null;
  const comparisonDraftId = typeof comparison?.capcutDraftId === "string" ? comparison.capcutDraftId.trim() : "";
  const explicitDraftId = link && typeof link === "object" && typeof link.draftId === "string" ? link.draftId.trim() : "";
  if (comparisonDraftId && explicitDraftId && comparisonDraftId !== explicitDraftId) return "Un projet Studio ne peut pas référencer deux projets CapCut différents.";
  return null;
}
function folder(owner, project) {
  if (!owner) throw new Error("Compte absent.");
  return path.join(ROOT, hash(owner), id(project));
}
async function bounded(request, max) {
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    size += chunk.length;
    if (size > max) throw new Error("Fichier trop volumineux.");
    chunks.push(chunk);
  }
  return Buffer.concat(chunks);
}
function fileType(bytes) {
  if (
    bytes.subarray(0, 8).equals(Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]))
  )
    return ["image/png", ".png"];
  if (bytes[0] === 255 && bytes[1] === 216 && bytes[2] === 255)
    return ["image/jpeg", ".jpg"];
  if (
    bytes.toString("ascii", 0, 4) === "RIFF" &&
    bytes.toString("ascii", 8, 12) === "WEBP"
  )
    return ["image/webp", ".webp"];
  if (bytes.toString("ascii", 4, 8) === "ftyp") return ["video/mp4", ".mp4"];
  if (bytes.subarray(0, 4).equals(Buffer.from([26, 69, 223, 163])))
    return ["video/webm", ".webm"];
  throw new Error("Format accepté : PNG, JPEG, WebP, MP4/MOV ou WebM.");
}
async function persist(dir, mediaId, bytes, kind, attemptId, name) {
  id(mediaId);
  if (!["image", "clip", "final"].includes(kind))
    throw new Error("Type de média invalide.");
  const [mimeType, ext] = fileType(bytes);
  if ((kind === "image") !== mimeType.startsWith("image/"))
    throw new Error("Le fichier ne correspond pas au type attendu.");
  const digest = hash(bytes);
  await mkdir(dir, { recursive: true });
  const existing = await readFile(path.join(dir, mediaId + ".json"), "utf8")
    .then(JSON.parse)
    .catch((e) => {
      if (e.code === "ENOENT") return null;
      throw e;
    });
  if (existing) {
    if (
      existing.sha256 !== digest ||
      existing.kind !== kind ||
      existing.attemptId !== attemptId
    )
      throw new Error("Identifiant d’import déjà utilisé.");
    return existing;
  }
  const temporary = path.join(dir, randomUUID() + ".pending" + ext);
  await writeFile(temporary, bytes, { flag: "wx" });
  const probe = await runLocalCommand(
    ffmpeg,
    [
      "-hide_banner",
      "-protocol_whitelist",
      "file,pipe",
      "-i",
      temporary,
      "-map",
      "0:v:0",
      "-frames:v",
      "1",
      "-f",
      "null",
      "-",
    ],
    { timeoutMs: 30000, maxStderrBytes: 14000 },
  );
  const dimensions = probe.stderr.match(/Video:[^\r\n]*?(\d{2,5})x(\d{2,5})/i),
    duration = probe.stderr.match(/Duration:\s*(\d+):(\d+):([\d.]+)/);
  if (probe.code !== 0 || !dimensions)
    throw new Error(
      "Fichier illisible : aucun média n’a été ajouté au projet.",
    );
  const width = Number(dimensions[1]),
    height = Number(dimensions[2]),
    durationMs = duration
      ? Math.round(
          (Number(duration[1]) * 3600 +
            Number(duration[2]) * 60 +
            Number(duration[3])) *
            1000,
        )
      : 0;
  if (width > 8192 || height > 8192 || (kind !== "image" && durationMs <= 0))
    throw new Error("Dimensions ou durée non prises en charge.");
  const fileName =
    ([...String(name || mediaId)]
      .map((c) => (c === "/" || c === "\\" || c.charCodeAt(0) < 32 ? "_" : c))
      .join("")
      .slice(0, 160)
      .replace(/\.[^.]+$/, "") || mediaId) + ext;
  const media = {
    id: mediaId,
    kind,
    attemptId,
    fileName,
    mimeType,
    size: bytes.length,
    sha256: digest,
    width,
    height,
    durationMs,
    createdAt: new Date().toISOString(),
  };
  await rename(temporary, path.join(dir, mediaId + ".bin"));
  const metadata = path.join(dir, mediaId + ".pending.json");
  await writeFile(metadata, JSON.stringify(media));
  await rename(metadata, path.join(dir, mediaId + ".json"));
  return media;
}
async function mediaBytes(dir, media) {
  const bytes = await readFile(path.join(dir, id(media.id) + ".bin"));
  if (bytes.length !== media.size || hash(bytes) !== media.sha256)
    throw new Error(`Fichier absent ou corrompu : ${media.fileName}`);
  return bytes;
}
function json(response, status, data) {
  response.writeHead(status, {
    "Content-Type": "application/json",
    "Cache-Control": "no-store",
  });
  response.end(JSON.stringify(data));
}

export async function handleProductionMedia(request, response) {
  const url = new URL(request.url, "http://127.0.0.1");
  if (!url.pathname.startsWith("/api/production-media/")) return false;
  if (
    request.headers.origin ||
    request.headers["sec-fetch-site"] ||
    request.headers["x-track-internal"] !== "production-v1"
  ) {
    json(response, 403, { error: "Accès réservé au serveur local du projet." });
    return true;
  }
  let ownsBusy = false;
  try {
    const [, , , projectId, operation, mediaId] = url.pathname.split("/");
    const owner = request.headers["x-track-owner"];
    const dir = folder(owner, projectId);
    if (operation === "file" && request.method === "GET") {
      const media = JSON.parse(
        await readFile(path.join(dir, id(mediaId) + ".json"), "utf8"),
      );
      const file = path.join(dir, media.id + ".bin");
      const info = await stat(file);
      if (info.size !== media.size) throw new Error("Fichier incomplet.");
      let start = 0,
        end = info.size - 1;
      const range = request.headers.range;
      if (range) {
        const m = /^bytes=(\d+)-(\d*)$/.exec(range);
        if (!m) {
          response.writeHead(416, { "Content-Range": `bytes */${info.size}` });
          response.end();
          return true;
        }
        start = Number(m[1]);
        end = m[2] ? Math.min(Number(m[2]), end) : end;
        if (start > end) {
          response.writeHead(416, { "Content-Range": `bytes */${info.size}` });
          response.end();
          return true;
        }
      }
      response.writeHead(range ? 206 : 200, {
        "Content-Type": media.mimeType,
        "Content-Length": end - start + 1,
        "Accept-Ranges": "bytes",
        "Cache-Control": "no-store",
        "X-Content-Type-Options": "nosniff",
        "Content-Disposition": `${url.searchParams.has("download") ? "attachment" : "inline"}; filename*=UTF-8''${encodeURIComponent(media.fileName)}`,
        ...(range
          ? { "Content-Range": `bytes ${start}-${end}/${info.size}` }
          : {}),
      });
      createReadStream(file, { start, end })
        .on("error", () => response.destroy())
        .pipe(response);
      return true;
    }
    if (request.method !== "POST")
      throw new Error("Méthode non prise en charge.");
    if (busy) {
      json(response, 429, {
        error: "Un import ou export est en cours. Réessaie après sa fin.",
      });
      return true;
    }
    busy = true;
    ownsBusy = true;
    if (operation === "upload") {
      const bytes = await bounded(request, MAX);
      const media = await persist(
        dir,
        url.searchParams.get("id"),
        bytes,
        url.searchParams.get("kind"),
        url.searchParams.get("attemptId") || null,
        decodeURIComponent(request.headers["x-file-name"] || "media"),
      );
      json(response, 201, { media });
      return true;
    }
    if (operation === "verify") {
      const body = JSON.parse((await bounded(request, 1024 * 1024)).toString());
      if (!Array.isArray(body.media) || body.media.length > 10)
        throw new Error("Liste de médias invalide.");
      for (const media of body.media) await mediaBytes(dir, media);
      json(response, 200, { verified: true });
      return true;
    }
    if (operation === "archive") {
      const body = JSON.parse(
          (await bounded(request, 6 * 1024 * 1024)).toString(),
        ),
        project = body.project;
      if (project.projectId !== projectId)
        throw new Error("Projet incohérent.");
      const backup = body.mode === "backup";
      const entries = [],
        media = backup
          ? project.workflow.media
          : project.workflow.media.filter((m) => body.mediaIds.includes(m.id));
      let total = 0;
      for (const m of media) {
        const bytes = await mediaBytes(dir, m);
        total += bytes.length;
        if (total > MAX_ARCHIVE)
          throw new Error(
            "Archive supérieure à 512 Mo. Répartis la production en plusieurs projets.",
          );
        entries.push([`media/${m.id}/${m.fileName}`, bytes]);
      }
      const originalImages = [];
      if (backup)
        for (const asset of project.assets) {
          if (!asset.src.startsWith("/production/")) continue;
          const file = path.resolve(PUBLIC, "." + asset.src);
          if (!file.startsWith(PUBLIC + path.sep))
            throw new Error("Chemin de source invalide.");
          const bytes = await readFile(file);
          total += bytes.length;
          if (total > MAX_ARCHIVE) throw new Error("Archive trop volumineuse.");
          const name = `sources/${id(asset.id)}${fileType(bytes)[1]}`;
          entries.push([name, bytes]);
          originalImages.push({
            assetId: asset.id,
            entry: name,
            sha256: hash(bytes),
          });
        }
      const manifest = {
        format: "track-production-backup",
        schemaVersion: 1,
        mode: body.mode,
        exportedAt: new Date().toISOString(),
        project,
        tree: body.tree ?? null,
        originalImages,
        media: media.map((m) => ({
          id: m.id,
          entry: `media/${m.id}/${m.fileName}`,
          sha256: m.sha256,
        })),
      };
      entries.push([
        "manifest.json",
        Buffer.from(JSON.stringify(manifest, null, 2)),
      ]);
      entries.push([
        "LIRE-MOI.txt",
        Buffer.from(
          backup
            ? "Sauvegarde complète du projet et des fichiers importés. Restaurer depuis le Deck. Conserver une copie hors de cette machine."
            : "Pack de médias pour montage manuel dans CapCut. Importer les clips dans l’ordre indiqué par les fichiers prompts. Aucun projet CapCut propriétaire ni montage automatique. Le manifest conserve toutes les décisions.\n" +
                (body.partial
                  ? "PACK PARTIEL — scènes manquantes, ne pas publier sans compléter."
                  : ""),
        ),
      ]);
      for (const scene of project.scenes
        .slice()
        .sort((a, b) => a.order - b.order)) {
        const selected = project.workflow.selectedClips[scene.id],
          m = media.find((m) => m.id === selected),
          a = project.workflow.attempts.find((a) => a.id === m?.attemptId);
        if (a)
          entries.push([
            `prompts/${String(scene.order).padStart(3, "0")}-${id(scene.id)}.txt`,
            Buffer.from(
              `${scene.title}\nClip : media/${m.id}/${m.fileName}\nVersion : ${a.promptVersion}\n\n${a.prompt}`,
            ),
          ]);
      }
      const bytes = writeZip(entries);
      response.writeHead(200, {
        "Content-Type": "application/zip",
        "Content-Length": bytes.length,
        "Cache-Control": "no-store",
        "Content-Disposition": `attachment; filename="${id(projectId)}-${backup ? "sauvegarde" : "capcut"}.zip"`,
      });
      response.end(bytes);
      return true;
    }
    if (operation === "restore") {
      const files = readZip(await bounded(request, MAX_ARCHIVE));
      const manifest = JSON.parse(
        files.get("manifest.json")?.toString() || "null",
      );
      if (
        manifest?.format !== "track-production-backup" ||
        manifest.schemaVersion !== 1 ||
        manifest.mode !== "backup" ||
        !Array.isArray(manifest.media) ||
        !Array.isArray(manifest.originalImages) ||
        manifest.media.length > 500
      )
        throw new Error(
          "Une sauvegarde complète de cette interface est nécessaire.",
        );
      const project = manifest.project;
      const invariantError = capcutLinkInvariantError(project);
      if (invariantError) throw new Error(invariantError);
      if (!project?.workflow?.media) throw new Error("Projet manquant.");
      for (const m of project.workflow.media) {
        const entry = manifest.media.find((e) => e.id === m.id),
          bytes = files.get(entry?.entry);
        if (!bytes || hash(bytes) !== m.sha256)
          throw new Error("Fichier absent ou empreinte incorrecte.");
      }
      const replacements = new Map();
      for (const m of project.workflow.media) {
        const entry = manifest.media.find((e) => e.id === m.id);
        await persist(
          dir,
          m.id,
          files.get(entry.entry),
          m.kind,
          m.attemptId,
          m.fileName,
        );
      }
      for (const a of project.assets) {
        const bundled = manifest.originalImages.find((e) => e.assetId === a.id);
        if (bundled) {
          const bytes = files.get(bundled.entry);
          if (!bytes || hash(bytes) !== bundled.sha256)
            throw new Error("Image source absente ou corrompue.");
          const m = await persist(
            dir,
            randomUUID(),
            bytes,
            "image",
            null,
            a.fileName,
          );
          project.workflow.media.push(m);
          const src = `/api/content-production/projects/${projectId}/media/${m.id}`;
          replacements.set(a.src, src);
          a.src = src;
        } else if (
          a.src.startsWith(
            `/api/content-production/projects/${project.projectId}/media/`,
          )
        ) {
          const src = a.src.replace(
            `/projects/${project.projectId}/`,
            `/projects/${projectId}/`,
          );
          replacements.set(a.src, src);
          a.src = src;
        } else
          throw new Error(
            "Source externe non incluse : importe-la dans le projet avant de sauvegarder.",
          );
      }
      for (const a of project.workflow.attempts) {
        const old = a.inputSnapshot;
        const snap = JSON.parse(old);
        if (snap.source && replacements.has(snap.source.src))
          snap.source.src = replacements.get(snap.source.src);
        a.inputSnapshot = JSON.stringify(snap);
        for (const r of project.workflow.reviews)
          if (r.attemptId === a.id && r.inputSnapshot === old)
            r.inputSnapshot = a.inputSnapshot;
      }
      project.projectId = projectId;
      project.revision = 0;
      project.origin = null;
      project.archivedAt = null;
      project.title += " · restauré";
      // The restored Studio copy has a new title and cannot reuse the
      // original CapCut project. Detach the relationship explicitly instead
      // of persisting a title mismatch or stealing the original link.
      project.capcutDrafts = [];
      if (project.comparison && typeof project.comparison === "object" && !Array.isArray(project.comparison)) {
        project.comparison = {
          ...project.comparison,
          planStatus: "brouillon",
          capcutProjectPath: "",
          capcutDraftId: "",
          capcutCreatedAt: "",
          capcutTimelineProfile: null,
        };
      }
      project.workflow.events.push({
        id: randomUUID(),
        type: "restored",
        detail:
          "Copie restaurée depuis une sauvegarde ; décisions historiques conservées, liaison CapCut non reprise car le titre de la copie est différent.",
        actor: owner,
        createdAt: new Date().toISOString(),
      });
      json(response, 201, { project, tree: manifest.tree });
      return true;
    }
    throw new Error("Opération inconnue.");
  } catch (error) {
    if (!response.headersSent)
      json(response, error?.code === "ENOENT" ? 404 : 422, {
        error: error instanceof Error ? error.message : "Opération impossible.",
      });
    else response.destroy();
  } finally {
    if (ownsBusy) busy = false;
  }
  return true;
}
