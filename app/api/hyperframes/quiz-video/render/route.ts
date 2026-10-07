import { ProductionError } from "../../../../domain/production-workflow";
import { normalizeQuizVideoDraft, getQuizVideoTemplate, runQuizVideoPreflight, QUIZ_VIDEO_FPS } from "../../../../domain/quiz-video";
import { buildQuizVideoHyperFramesComponent } from "../../../../domain/quiz-video-hyperframes/component";
import { quizVideoTiming } from "../../../../domain/quiz-video-hyperframes/timing";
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
    const draft = normalizeQuizVideoDraft(body.draft && typeof body.draft === "object" ? body.draft as never : {});
    const template = getQuizVideoTemplate(draft.templateId);
    const preflight = runQuizVideoPreflight(draft);
    if (!preflight.ready) throw new ProductionError("Rendu HyperFrames bloqué · " + (preflight.blockers[0] || "vérifiez le quiz."), 422);
    const quality = body.quality === "final" ? "final" : "preview";
    const width = 1080;
    const height = 1920;
    const compositionHtml = buildQuizVideoHyperFramesComponent({
      draft, template, width, height, fps: QUIZ_VIDEO_FPS,
      stylesheetHref: "vendor/tailwind.css", gsapHref: "vendor/gsap.min.js",
    });
    const render = await createHyperFramesCompositionRender({
      projectId, ownerId: user.userId, quality, compositionHtml,
      compositionId: "quiz-video", outputName: "quiz-video",
      durationSeconds: quizVideoTiming(draft.durationSeconds, QUIZ_VIDEO_FPS).duration,
      width, height, outputWidth: quality === "preview" ? 540 : width,
      outputHeight: quality === "preview" ? 960 : height, fps: QUIZ_VIDEO_FPS,
    });
    return Response.json({ render }, { status: 202 });
  } catch (error) {
    return productionFailure(error);
  }
}
