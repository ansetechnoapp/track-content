import { isUnauthorized, requireRequestUser } from "../../../server/request-user";
import memoryIndex from "../../../../memory/index.md?raw";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    await requireRequestUser();
    const download = new URL(request.url).searchParams.get("download") === "1";
    return new Response(memoryIndex, {
      headers: {
        "Content-Type": "text/markdown; charset=utf-8",
        "Content-Disposition": `${download ? "attachment" : "inline"}; filename="memory-index.md"`,
        "Cache-Control": "no-store",
      },
    });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à la mémoire du projet." }, { status: 401 });
    return Response.json({ error: "Le référentiel mémoire n’est pas disponible." }, { status: 503 });
  }
}
