import { requireRequestUser } from "../../../server/request-user";
import { ideaDraftToMarkdown } from "../../../domain/idea-draft";
import { listIdeaDrafts } from "../../../server/idea-draft-service";
import { productionFailure } from "../../../server/production-http";

export const dynamic = "force-dynamic";

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const search = new URL(request.url).searchParams;
    const drafts = await listIdeaDrafts(user.userId, { includeArchived: true, includeDeleted: false });
    if (search.get("format") === "md") {
      const markdown = drafts.map((draft) => ideaDraftToMarkdown(draft)).join("\n\n---\n\n");
      return new Response(markdown, { headers: { "Content-Type": "text/markdown; charset=utf-8", "Content-Disposition": "attachment; filename=track-brouillons.md", "Cache-Control": "no-store" } });
    }
    return new Response(JSON.stringify({ schemaVersion: 1, exportedAt: new Date().toISOString(), drafts }, null, 2), { headers: { "Content-Type": "application/json; charset=utf-8", "Content-Disposition": "attachment; filename=track-brouillons.json", "Cache-Control": "no-store" } });
  } catch (error) {
    return productionFailure(error);
  }
}
