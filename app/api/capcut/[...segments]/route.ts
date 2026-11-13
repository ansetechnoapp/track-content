import { ProductionError } from "../../../domain/production-workflow";
import { assertProductionOrigin, productionFailure } from "../../../server/production-http";
import { requireRequestUser } from "../../../server/request-user";
import { localServiceUrl } from "../../../server/local-service-urls";

export const dynamic = "force-dynamic";

const LOCAL_CAPCUT_URL = localServiceUrl("speech", "/api/capcut");

function buildTarget(request: Request, segments: string[]) {
  const target = new URL(LOCAL_CAPCUT_URL + "/" + segments.map((segment) => encodeURIComponent(segment)).join("/"));
  target.search = new URL(request.url).search;
  return target;
}

async function proxy(request: Request, segments: string[], owner: string) {
  const headers = new Headers({
    "X-Track-Internal": "tools-v1",
    "X-Track-Owner": owner,
  });
  const contentType = request.headers.get("content-type");
  if (contentType) headers.set("Content-Type", contentType);
  const hasBody = request.method !== "GET" && request.method !== "HEAD";
  const body = hasBody ? await request.arrayBuffer() : undefined;

  try {
    const response = await fetch(buildTarget(request, segments), {
      method: request.method,
      headers,
      body,
      cache: "no-store",
    });
    return new Response(response.body, { status: response.status, headers: response.headers });
  } catch {
    throw new ProductionError("Le service CapCut local est indisponible. Lance le projet avec pnpm run dev.", 503);
  }
}

async function handle(request: Request, context: { params: Promise<{ segments: string[] }> }) {
  try {
    const user = await requireRequestUser();
    const { segments } = await context.params;
    if (!segments?.length) throw new ProductionError("La route CapCut locale est incomplète.", 404);
    if (request.method !== "GET" && request.method !== "HEAD") assertProductionOrigin(request);
    return await proxy(request, segments, user.userId);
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

export async function DELETE(request: Request, context: { params: Promise<{ segments: string[] }> }) {
  return handle(request, context);
}
