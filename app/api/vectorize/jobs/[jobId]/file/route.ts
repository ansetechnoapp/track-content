import { productionFailure } from "../../../../../server/production-http";
import { requireRequestUser } from "../../../../../server/request-user";

const LOCAL_CAPCUT_URL = "http://127.0.0.1:8789/api/capcut";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

export async function GET(request: Request, context: { params: Promise<{ jobId: string }> }) {
  try {
    const user = await requireRequestUser();
    const { jobId } = await context.params;
    const fileName = new URL(request.url).searchParams.get("name") || "";
    try {
      const response = await fetch(`${LOCAL_CAPCUT_URL}/vectorize/jobs/${encodeURIComponent(decodeURIComponent(jobId))}/file?name=${encodeURIComponent(fileName)}`, { headers: { "X-Track-Owner": user.userId }, cache: "no-store" });
      const headers = new Headers(response.headers);
      headers.delete("connection");
      return new Response(response.body, { status: response.status, headers });
    } catch {
      return Response.json({ error: "Le moteur local de vectorisation est indisponible. Redémarre le serveur local puis réessaie." }, { status: 503 });
    }
  } catch (error) {
    return productionFailure(error);
  }
}
