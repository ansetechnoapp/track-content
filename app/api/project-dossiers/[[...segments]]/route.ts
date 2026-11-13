import { localServiceUrl } from "../../../server/local-service-urls";
import { ProductionError } from "../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import {
  getContentProductionProject,
  listContentProductionProjects,
} from "../../../server/content-production-project-service";
import {
  projectDossierMatchesOwnerProject,
  readProjectDossierIdentity,
} from "../../../server/project-dossier-identity";
import { requireRequestUser } from "../../../server/request-user";

export const dynamic = "force-dynamic";

const LOCAL_DOSSIER_URL = localServiceUrl("dossier", "/api/project-dossiers");
const MAX_DOSSIER_REQUEST_BYTES = 104_096;

type DossierSummary = { folderId: string; title: string; contentType?: string; projectId: string; draftId: string };
type DossierDetail = { files?: { "Info.md"?: unknown } };

function isDossierDetail(value: unknown): value is DossierDetail {
  if (!value || typeof value !== "object" || Array.isArray(value) || !("files" in value)) return false;
  return Boolean(value.files && typeof value.files === "object" && !Array.isArray(value.files));
}

function isDossierSummary(value: unknown): value is DossierSummary {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  const summary = value as Record<string, unknown>;
  return isFolderId(typeof summary.folderId === "string" ? summary.folderId : undefined)
    && typeof summary.title === "string"
    && typeof summary.projectId === "string"
    && typeof summary.draftId === "string"
    && (summary.contentType === undefined || typeof summary.contentType === "string");
}

function isFolderId(value: string | undefined): value is string {
  return Boolean(value && /^\d{8,}$/.test(value));
}

function assertDossierWriteOrigin(request: Request) {
  assertProductionOrigin(request);
  const origin = request.headers.get("origin");
  if (!origin || origin !== new URL(request.url).origin) {
    throw new ProductionError("Cette écriture de Dossiers doit provenir de l’interface du projet.", 403);
  }
}

function localUrl(request: Request, path: string) {
  const target = new URL(`${LOCAL_DOSSIER_URL}${path}`);
  target.search = new URL(request.url).search;
  return target;
}

async function fetchLocal(request: Request, path: string, init?: RequestInit) {
  try {
    return await fetch(localUrl(request, path), { ...init, cache: "no-store" });
  } catch {
    throw new ProductionError("Le service local des Dossiers est indisponible. Lance le projet avec pnpm run dev.", 503);
  }
}

async function readJson<T>(response: Response): Promise<T> {
  try {
    return await response.json() as T;
  } catch {
    throw new ProductionError("Le service local des Dossiers a renvoyé une réponse JSON invalide.", 502);
  }
}

async function forward(response: Response) {
  return new Response(response.body, { status: response.status, headers: response.headers });
}

async function readBoundedBody(request: Request): Promise<ArrayBuffer> {
  const declaredLength = Number(request.headers.get("content-length"));
  if (Number.isFinite(declaredLength) && declaredLength > MAX_DOSSIER_REQUEST_BYTES) {
    throw new ProductionError("La requête de remarques dépasse la taille autorisée.", 413);
  }
  const reader = request.body?.getReader();
  if (!reader) return new ArrayBuffer(0);
  const chunks: Uint8Array[] = [];
  let totalBytes = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      if (value.byteLength > MAX_DOSSIER_REQUEST_BYTES - totalBytes) {
        void reader.cancel().catch(() => undefined);
        throw new ProductionError("La requête de remarques dépasse la taille autorisée.", 413);
      }
      totalBytes += value.byteLength;
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }
  const body = new ArrayBuffer(totalBytes);
  const bytes = new Uint8Array(body);
  let offset = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return body;
}

async function detailForFolder(request: Request, folderId: string) {
  const response = await fetchLocal(request, `/${encodeURIComponent(folderId)}`);
  if (!response.ok) return { ok: false, response } as const;
  const detail = await readJson<unknown>(response);
  if (!isDossierDetail(detail)) {
    throw new ProductionError("Le service local des Dossiers a renvoyé un dossier incomplet.", 502);
  }
  return { ok: true, response, detail } as const;
}

async function isOwnedDossier(
  owner: string,
  detail: DossierDetail,
) {
  const identity = readProjectDossierIdentity(detail.files?.["Info.md"]);
  if (!identity) return false;
  const project = await getContentProductionProject(owner, identity.projectId);
  return projectDossierMatchesOwnerProject(identity, project);
}

async function handle(request: Request, context: { params: Promise<{ segments?: string[] }> }) {
  try {
    const user = await requireRequestUser();
    const { segments = [] } = await context.params;

    if (request.method === "GET" && segments.length === 0) {
      const response = await fetchLocal(request, "");
      if (!response.ok) return forward(response);
      const payload = await readJson<{ projects?: unknown }>(response);
      if (!Array.isArray(payload.projects) || !payload.projects.every(isDossierSummary)) {
        throw new ProductionError("Le service Dossiers doit exposer les identifiants Studio et CapCut. Redémarre pnpm run dev pour mettre à jour le service local.", 503);
      }
      const projects = payload.projects;
      const ownedProjects = await listContentProductionProjects(user.userId, { includeArchived: true });
      const projectsById = new Map(ownedProjects.map((project) => [project.projectId, project]));
      const visible = projects.filter((dossier) => {
        if (!isFolderId(dossier.folderId)) return false;
        const identity = dossier.projectId ? { projectId: dossier.projectId, draftId: dossier.draftId } : null;
        return projectDossierMatchesOwnerProject(identity, identity ? projectsById.get(identity.projectId) : null);
      });
      return Response.json({ projects: visible }, { headers: { "Cache-Control": "no-store" } });
    }

    if (segments.length === 1 && isFolderId(segments[0]) && request.method === "GET") {
      const result = await detailForFolder(request, segments[0]);
      if (!result.ok) return forward(result.response);
      if (!await isOwnedDossier(user.userId, result.detail)) {
        return Response.json({ error: "Dossier de projet introuvable." }, { status: 404, headers: { "Cache-Control": "no-store" } });
      }
      return Response.json(result.detail, { headers: { "Cache-Control": "no-store" } });
    }

    if (segments.length === 2 && isFolderId(segments[0]) && segments[1] === "users" && request.method === "PUT") {
      assertDossierWriteOrigin(request);
      const dossier = await detailForFolder(request, segments[0]);
      if (!dossier.ok) return forward(dossier.response);
      if (!await isOwnedDossier(user.userId, dossier.detail)) {
        return Response.json({ error: "Dossier de projet introuvable." }, { status: 404, headers: { "Cache-Control": "no-store" } });
      }
      const body = await readBoundedBody(request);
      const headers = new Headers({
        "Content-Type": request.headers.get("content-type") || "application/json",
        // The local service requires Origin for this write. It is reconstructed
        // only after an explicit same-origin browser Origin has been verified.
        Origin: new URL(request.url).origin,
      });
      return forward(await fetchLocal(request, `/${encodeURIComponent(segments[0])}/users`, {
        method: "PUT",
        headers,
        body,
      }));
    }

    return Response.json({ error: "Route Dossiers introuvable." }, { status: 404, headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    return productionFailure(error, { unavailableMessage: "Le service local des Dossiers est indisponible. Lance le projet avec pnpm run dev." });
  }
}

export async function GET(request: Request, context: { params: Promise<{ segments?: string[] }> }) {
  return handle(request, context);
}

export async function PUT(request: Request, context: { params: Promise<{ segments?: string[] }> }) {
  return handle(request, context);
}
