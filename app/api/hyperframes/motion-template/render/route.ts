import { ProductionError } from "../../../../domain/production-workflow";
import { getMotionTemplate, motionTemplateDimensions, normalizeTemplateVideoDraft, runTemplatePreflight } from "../../../../domain/motion-template-catalog";
import { buildMotionHyperFramesComponent } from "../../../../domain/motion-hyperframes/component";
import { motionHyperFramesDurationFor } from "../../../../domain/motion-hyperframes/timing";
import { assertProductionOrigin, productionFailure } from "../../../../server/production-http";
import { requireRequestUser } from "../../../../server/request-user";
import { getStudioContentProject } from "../../../../server/studio-content-project";
import { createHyperFramesMotionRender } from "../../../../../tools/hyperframes-render-service.mjs";
import { localServiceUrl } from "../../../../server/local-service-urls";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

const MEDIA_BASE_URL = localServiceUrl("video", "/api/motion/media");

export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    assertProductionOrigin(request);
    const body = await request.json().catch(() => ({})) as { projectId?: string; quality?: string; draft?: unknown };
    const projectId = String(body.projectId || "").trim();
    if (!projectId || !(await getStudioContentProject(user.userId, projectId))) {
      throw new ProductionError("Le projet Studio demandé est introuvable ou ne vous appartient pas.", 404);
    }
    const draft = normalizeTemplateVideoDraft(body.draft);
    const template = getMotionTemplate(draft.templateId);
    if (template.id !== draft.templateId) throw new ProductionError("Le template Motion demandé est introuvable.", 422);
    const preflight = runTemplatePreflight(draft);
    if (!preflight.ready) throw new ProductionError(`Rendu HyperFrames bloqué · ${preflight.blockers[0] || "vérifiez le storyboard."}`, 422);
    const quality = body.quality === "final" ? "final" : "preview";
    // L’aperçu réduit garde le cadrage de la composition et ne la remet pas en page.
    const canvas = motionTemplateDimensions(draft.format);
    const output = motionTemplateDimensions(draft.format, quality === "preview" ? 0.5 : 1);
    const durationSeconds = motionHyperFramesDurationFor(draft.durationSeconds, 30);
    const compositionHtml = buildMotionHyperFramesComponent({
      draft,
      template,
      mediaBaseUrl: `${MEDIA_BASE_URL}?projectId=${encodeURIComponent(projectId)}`,
      width: canvas.width,
      height: canvas.height,
      fps: 30,
      stylesheetHref: "vendor/tailwind.css",
      gsapHref: "vendor/gsap.min.js",
    });
    const render = await createHyperFramesMotionRender({
      projectId,
      ownerId: user.userId,
      quality,
      compositionHtml,
      durationSeconds,
      width: canvas.width,
      height: canvas.height,
      outputWidth: output.width,
      outputHeight: output.height,
      fps: 30,
      includeAudio: Boolean(draft.voiceAssetId),
    });
    return Response.json({ render }, { status: 202 });
  } catch (error) {
    return productionFailure(error);
  }
}

