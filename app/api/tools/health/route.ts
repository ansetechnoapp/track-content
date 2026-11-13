import { ProductionError } from "../../../domain/production-workflow";
import { productionFailure } from "../../../server/production-http";
import { requireRequestUser } from "../../../server/request-user";
import { localServiceUrl } from "../../../server/local-service-urls";

export const dynamic = "force-dynamic";

async function checkService(id: string, label: string, url: string) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 4000);
  try {
    const response = await fetch(url, { signal: controller.signal, cache: "no-store" });
    const body = await response.json().catch(() => null) as { ready?: boolean; activeJobs?: number; worktreeId?: string | null } | null;
    const correctWorktree = !process.env.TRACK_WORKTREE_ID || body?.worktreeId === process.env.TRACK_WORKTREE_ID;
    return {
      id,
      label,
      ready: response.ok && body?.ready === true && correctWorktree,
      detail: !correctWorktree ? "Le service répond depuis un autre worktree" : response.ok && body?.ready === true ? "Prêt" : "Réponse reçue, contrôle requis",
      activeJobs: typeof body?.activeJobs === "number" ? body.activeJobs : 0,
    };
  } catch {
    return { id, label, ready: false, detail: "Service local indisponible", activeJobs: 0 };
  } finally {
    clearTimeout(timeout);
  }
}

export async function GET() {
  try {
    await requireRequestUser();
    const services = await Promise.all([
      checkService("video", "Extraction vidéo · FFmpeg", localServiceUrl("video", "/health")),
      checkService("speech", "Voix et analyse", localServiceUrl("speech", "/health")),
    ]);
    return Response.json({
      services,
      ready: services.every((service) => service.ready),
      checkedAt: new Date().toISOString(),
    }, { headers: { "Cache-Control": "no-store" } });
  } catch (error) {
    return productionFailure(error instanceof Error ? error : new ProductionError("Santé des services indisponible.", 503));
  }
}
