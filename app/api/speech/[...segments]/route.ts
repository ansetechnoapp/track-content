import { ProductionError } from "../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import { requireRequestUser } from "../../../server/request-user";

export const dynamic = "force-dynamic";
export const runtime = "edge";

const LOCAL_SPEECH_URL = "http://127.0.0.1:8789";
const MAX_SMALL_SPEECH_BODY_BYTES = 2 * 1024 * 1024;
const MAX_VOICE_POLISH_BODY_BYTES = 116 * 1024 * 1024;

function assertBrowserMutationOrigin(request: Request) {
  assertProductionOrigin(request);
  if (request.headers.get("origin") !== new URL(request.url).origin) {
    throw new ProductionError("Cette écriture doit provenir de l’interface du projet.", 403);
  }
}

function requestBodyLimit(upstreamPath: string) {
  return upstreamPath === "/api/speech/voice-polish"
    ? MAX_VOICE_POLISH_BODY_BYTES
    : MAX_SMALL_SPEECH_BODY_BYTES;
}

function resolveUpstreamPath(segments: string[], method: string): string | null {
  const path = segments.join("/");

  if (path === "health" && method === "GET") return "/health";
  if ((path === "voice-polish/health" || path === "tts/health") && method === "GET") {
    return `/api/speech/${path}`;
  }
  if ((path === "voice-polish" || path === "tts" || path === "analyze") && method === "POST") {
    return `/api/speech/${path}`;
  }
  if (
    segments.length === 3 &&
    (segments[0] === "voice-polish" || segments[0] === "tts") &&
    /^[A-Za-z0-9_-]+$/.test(segments[1]) &&
    (method === "GET" || method === "HEAD")
  ) {
    const allowedResource = segments[2] === "audio" || segments[2] === "subtitles" ||
      (segments[0] === "voice-polish" && segments[2] === "report");
    if (allowedResource) return `/api/speech/${segments.map((segment) => encodeURIComponent(segment)).join("/")}`;
  }

  return null;
}

function buildTarget(request: Request, upstreamPath: string) {
  const target = new URL(upstreamPath, LOCAL_SPEECH_URL);
  target.search = new URL(request.url).search;
  return target;
}

async function proxy(request: Request, upstreamPath: string, owner: string) {
  const headers = new Headers({
    "X-Track-Internal": "tools-v1",
    "X-Track-Owner": owner,
  });
  for (const name of ["content-type", "range", "if-range"]) {
    const value = request.headers.get(name);
    if (value) headers.set(name, value);
  }

  let bodyTooLarge = false;
  try {
    const hasBody = request.method !== "GET" && request.method !== "HEAD";
    let body: ReadableStream<Uint8Array> | undefined;
    if (hasBody) {
      const limit = requestBodyLimit(upstreamPath);
      const declaredLength = Number(request.headers.get("content-length"));
      if (Number.isFinite(declaredLength) && declaredLength > limit) {
        throw new ProductionError("La requête Speech dépasse la limite autorisée.", 413);
      }
      if (!request.body) throw new ProductionError("Le corps de la requête Speech est vide.", 400);

      let receivedBytes = 0;
      body = request.body.pipeThrough(new TransformStream<Uint8Array, Uint8Array>({
        transform(chunk, controller) {
          receivedBytes += chunk.byteLength;
          if (receivedBytes > limit) {
            bodyTooLarge = true;
            controller.error(new Error("La requête Speech dépasse la limite autorisée."));
            return;
          }
          controller.enqueue(chunk);
        },
      }));
    }
    const response = await fetch(buildTarget(request, upstreamPath), {
      method: request.method,
      headers,
      body,
      cache: "no-store",
    });
    return new Response(response.body, {
      status: response.status,
      statusText: response.statusText,
      headers: response.headers,
    });
  } catch (error) {
    if (error instanceof ProductionError) throw error;
    if (bodyTooLarge) throw new ProductionError("La requête Speech dépasse la limite autorisée.", 413);
    if (request.signal.aborted) throw new ProductionError("La requête Speech a été interrompue.", 400);
    throw new ProductionError("Le service Speech local est indisponible. Lance le projet avec pnpm run dev.", 503);
  }
}

async function handle(request: Request, context: { params: Promise<{ segments: string[] }> }) {
  try {
    const user = await requireRequestUser();
    const { segments } = await context.params;
    const upstreamPath = resolveUpstreamPath(segments || [], request.method);
    if (!upstreamPath) throw new ProductionError("Route Speech locale introuvable.", 404);
    if (request.method !== "GET" && request.method !== "HEAD") assertBrowserMutationOrigin(request);
    return await proxy(request, upstreamPath, user.userId);
  } catch (error) {
    return productionFailure(error);
  }
}

export async function GET(request: Request, context: { params: Promise<{ segments: string[] }> }) {
  return handle(request, context);
}

export async function HEAD(request: Request, context: { params: Promise<{ segments: string[] }> }) {
  return handle(request, context);
}

export async function POST(request: Request, context: { params: Promise<{ segments: string[] }> }) {
  return handle(request, context);
}
