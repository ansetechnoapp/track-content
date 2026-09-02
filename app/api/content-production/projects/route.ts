import {
  listContentProductionProjects,
  saveContentProductionProject,
} from "../../../server/content-production-project-service";
import { readContentProductionProjectBody } from "../../../server/content-production-project-request";
import { requireRequestUser } from "../../../server/request-user";
import {
  productionFailure,
  productionResponse,
  readProductionJson,
} from "../../../server/production-http";
export const dynamic = "force-dynamic";
export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    return productionResponse({
      projects: await listContentProductionProjects(user.userId, {
        includeArchived:
          new URL(request.url).searchParams.get("includeArchived") === "true",
      }),
      ownerKey: user.userId,
    });
  } catch (error) {
    return productionFailure(error);
  }
}
export async function POST(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await readProductionJson(request);
    return productionResponse(
      {
        project: await saveContentProductionProject(
          user.userId,
          readContentProductionProjectBody(body),
          { requestId: body.requestId },
        ),
      },
      201,
    );
  } catch (error) {
    return productionFailure(error);
  }
}
