import { ProductionError } from "../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import { requireRequestUser } from "../../../server/request-user";
import { getStudioContentProject } from "../../../server/studio-content-project";
import { localServiceUrl } from "../../../server/local-service-urls";

const LOCAL_MOTION_MEDIA_URL = localServiceUrl("video", "/api/motion/media");
const MAX_MEDIA_BODY_BYTES = 16 * 1024 * 1024;

function assertMutationOrigin(request: Request) {
  assertProductionOrigin(request);
  // This route is the browser-facing boundary. Unlike the local service and CLI
  // clients, its POST/DELETE calls must carry the exact same-origin header.
  if (request.headers.get("origin") !== new URL(request.url).origin) {
    throw new ProductionError("Cette écriture doit provenir de l’interface du projet.", 403);
  }
}

async function readUploadProjectId(request: Request): Promise<string> {
  const declaredLength = Number(request.headers.get("content-length"));
  if (Number.isFinite(declaredLength) && declaredLength > MAX_MEDIA_BODY_BYTES) {
    throw new ProductionError("La requête média dépasse 16 Mo.", 413);
  }

  const reader = request.clone().body?.getReader();
  if (!reader) throw new SyntaxError("Le corps JSON est vide.");
  const chunks: Uint8Array[] = [];
  let size = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      size += value.byteLength;
      if (size > MAX_MEDIA_BODY_BYTES) {
        void reader.cancel().catch(() => undefined);
        throw new ProductionError("La requête média dépasse 16 Mo.", 413);
      }
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }

  const body = new Uint8Array(size);
  let offset = 0;
  for (const chunk of chunks) {
    body.set(chunk, offset);
    offset += chunk.byteLength;
  }

  let payload: unknown;
  try {
    payload = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(body));
  } catch (error) {
    if (error instanceof SyntaxError) throw error;
    throw new ProductionError("Le document JSON doit être encodé en UTF-8 valide.", 400);
  }
  const rawProjectId = payload && typeof payload === "object" && !Array.isArray(payload)
    ? (payload as Record<string, unknown>).projectId
    : undefined;
  const projectId = typeof rawProjectId === "string"
    ? rawProjectId.trim()
    : "";
  if (!projectId) throw new ProductionError("Projet Studio obligatoire.", 400);
  return projectId;
}

async function requireOwnedProject(ownerId: string, projectId: string) {
  const project = await getStudioContentProject(ownerId, projectId);
  if (!project) {
    throw new ProductionError("Le projet Studio demandé est introuvable ou ne vous appartient pas.", 404);
  }
}

async function fetchLocalMedia(target: URL, request: Request, method: "GET" | "POST" | "DELETE") {
  const headers = new Headers();
  const contentType = request.headers.get("content-type");
  if (contentType) headers.set("Content-Type", contentType);
  const range = request.headers.get("range");
  if (range) headers.set("Range", range);
  try {
    const response = await fetch(target, {
      method,
      headers,
      body: method === "POST" ? request.body : undefined,
      cache: "no-store",
    });
    return new Response(response.body, {
      status: response.status,
      statusText: response.statusText,
      headers: response.headers,
    });
  } catch {
    throw new ProductionError("Le service média local est indisponible. Lancez le projet avec pnpm run dev.", 503);
  }
}

export async function proxyMotionMediaUpload(request: Request): Promise<Response> {
  try {
    assertMutationOrigin(request);
    const user = await requireRequestUser();
    const projectId = await readUploadProjectId(request);
    await requireOwnedProject(user.userId, projectId);
    const target = new URL(LOCAL_MOTION_MEDIA_URL);
    target.search = new URL(request.url).search;
    return await fetchLocalMedia(target, request, "POST");
  } catch (error) {
    return productionFailure(error);
  }
}

export async function proxyMotionMediaAsset(
  request: Request,
  assetId: string,
  method: "GET" | "DELETE",
): Promise<Response> {
  try {
    if (method === "DELETE") assertMutationOrigin(request);
    const user = await requireRequestUser();
    const url = new URL(request.url);
    const projectId = url.searchParams.get("projectId")?.trim();
    if (!projectId) {
      throw new ProductionError(
        method === "DELETE"
          ? "Projet Studio obligatoire pour supprimer le média."
          : "Projet Studio obligatoire pour accéder au média.",
        400,
      );
    }
    await requireOwnedProject(user.userId, projectId);
    const target = new URL(`${LOCAL_MOTION_MEDIA_URL}/${encodeURIComponent(assetId)}`);
    target.search = url.search;
    return await fetchLocalMedia(target, request, method);
  } catch (error) {
    return productionFailure(error);
  }
}
