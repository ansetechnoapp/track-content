import { createReadStream } from "node:fs";
import { Readable } from "node:stream";
import { productionFailure } from "../../../../../server/production-http";
import { requireRequestUser } from "../../../../../server/request-user";
import { getHyperFramesRenderFile } from "../../../../../../tools/hyperframes-render-service.mjs";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

export async function GET(request: Request, context: { params: Promise<{ renderId: string }> }) {
  try {
    const user = await requireRequestUser();
    const { renderId } = await context.params;
    const format = new URL(request.url).searchParams.get("format") === "webm" ? "webm" : "mp4";
    const file = await getHyperFramesRenderFile(decodeURIComponent(renderId), format, user.userId);
    if (!file) return Response.json({ error: "Fichier HyperFrames indisponible." }, { status: 404 });
    return new Response(Readable.toWeb(createReadStream(file.filePath)) as ReadableStream, {
      headers: { "Content-Type": file.contentType, "Content-Length": String(file.size), "Content-Disposition": `inline; filename="${file.fileName}"`, "Cache-Control": "private, max-age=3600" },
    });
  } catch (error) {
    return productionFailure(error);
  }
}
