import { ProductionError } from "../../../../domain/production-workflow";
import { localMedia } from "../../../../server/production-media";
import { requireRequestUser } from "../../../../server/request-user";
import { productionFailure } from "../../../../server/production-http";

export const dynamic = "force-dynamic";

const SOURCE_KEYS = new Set(["a", "b"]);

export async function GET(request: Request) {
  try {
    const user = await requireRequestUser();
    const params = new URL(request.url).searchParams;
    const key = params.get("key") || "";
    if (!SOURCE_KEYS.has(key)) {
      throw new ProductionError("Source locale inconnue.", 400);
    }

    const operation = `local-source?key=${key}${params.get("download") === "1" ? "&download=1" : ""}`;
    const response = await localMedia(request, user.userId, "comparison", operation, {
      headers: request.headers.has("range")
        ? { Range: request.headers.get("range")! }
        : {},
    });
    return new Response(response.body, {
      status: response.status,
      headers: response.headers,
    });
  } catch (error) {
    return productionFailure(error);
  }
}
