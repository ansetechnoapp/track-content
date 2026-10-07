import { ProductionError } from "../../../../domain/production-workflow";
import { DYNAMIC_TEXT_FPS, getDynamicTextTemplate, normalizeDynamicTextDraft, runDynamicTextPreflight } from "../../../../domain/dynamic-text";
import { buildDynamicTextHyperFramesComponent } from "../../../../domain/dynamic-text-hyperframes/component";
import { dynamicTextDuration } from "../../../../domain/dynamic-text-hyperframes/timing";
import { assertProductionOrigin, productionFailure } from "../../../../server/production-http";
import { requireRequestUser } from "../../../../server/request-user";
import { getStudioContentProject } from "../../../../server/studio-content-project";
import { createHyperFramesCompositionRender } from "../../../../../tools/hyperframes-render-service.mjs";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    assertProductionOrigin(request);
    const body = await request.json().catch(() => ({})) as { projectId?: string; quality?: string; draft?: unknown };
    const projectId = String(body.projectId || "").trim();
    if (!projectId || !(await getStudioContentProject(user.userId, projectId))) {
      throw new ProductionError("Le projet Studio demandé est introuvable ou ne vous appartient pas.", 404);
    }
    const draft = normalizeDynamicTextDraft(body.draft);
    const template = getDynamicTextTemplate(draft.templateId);
    const preflight = runDynamicTextPreflight(draft);
    if (!preflight.ready) throw new ProductionError("Rendu HyperFrames bloqué · " + (preflight.blockers[0] || "vérifiez le texte."), 422);
    const quality = body.quality === "final" ? "final" : "preview";
    const width = 1080;
    const height = 1920;
    const outputWidth = quality === "preview" ? 540 : width;
    const outputHeight = quality === "preview" ? 960 : height;
    const compositionHtml = buildDynamicTextHyperFramesComponent({
      draft, template, width, height, fps: DYNAMIC_TEXT_FPS,
      stylesheetHref: "vendor/tailwind.css", gsapHref: "vendor/gsap.min.js",
    });
    const render = await createHyperFramesCompositionRender({
      projectId, ownerId: user.userId, quality, compositionHtml,
      compositionId: "dynamic-text", outputName: "dynamic-text",
      durationSeconds: dynamicTextDuration(draft, DYNAMIC_TEXT_FPS),
      width, height, outputWidth, outputHeight, fps: DYNAMIC_TEXT_FPS,
    });
    return Response.json({ render }, { status: 202 });
  } catch (error) {
    return productionFailure(error);
  }
}
