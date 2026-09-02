import { requireRequestUser } from "../../../server/request-user";
import {
  productionFailure,
  productionResponse,
  readProductionJson,
} from "../../../server/production-http";
import { thoughtRepository } from "../../../server/thought-tree-service";
import { parseThoughtTree } from "../../../domain/thought-tree";
export const dynamic = "force-dynamic";
export async function GET() {
  try {
    const user = await requireRequestUser();
    return productionResponse({
      trees: await (await thoughtRepository()).list(user.userId),
      ownerKey: user.userId,
    });
  } catch (error) {
    return productionFailure(error);
  }
}
export async function PUT(request: Request) {
  try {
    const user = await requireRequestUser();
    const body = await readProductionJson(request);
    return productionResponse({
      tree: await (
        await thoughtRepository()
      ).save(user.userId, parseThoughtTree(body.tree), body.requestId),
    });
  } catch (error) {
    return productionFailure(error);
  }
}
