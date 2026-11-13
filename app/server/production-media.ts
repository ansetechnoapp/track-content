import { ProductionError } from "../domain/production-workflow";
import { localServiceUrl } from "./local-service-urls";
export async function localMedia(
  request: Request,
  owner: string,
  projectId: string,
  operation: string,
  init: RequestInit = {},
) {
  if (
    process.env.NODE_ENV !== "development" ||
    !["localhost", "127.0.0.1", "[::1]"].includes(new URL(request.url).hostname)
  )
    throw new ProductionError(
      "Les fichiers sont conservés sur cette machine. Ouvre le projet local pour importer ou exporter des médias. Aucun stockage payant n’a été activé.",
      503,
    );
  const headers = new Headers(init.headers);
  headers.set("X-Track-Internal", "production-v1");
  headers.set("X-Track-Owner", owner);
  let response: Response;
  try {
    response = await fetch(
      localServiceUrl("video", `/api/production-media/${encodeURIComponent(projectId)}/${operation}`),
      { ...init, headers },
    );
  } catch {
    throw new ProductionError(
      "Le service de fichiers local est indisponible. Redémarre le projet avec pnpm run dev.",
      503,
    );
  }
  if (!response.ok) {
    const body = (await response.json()) as { error?: string };
    throw new ProductionError(
      body.error || "Fichier indisponible.",
      response.status,
    );
  }
  return response;
}
