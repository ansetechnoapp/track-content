import { ProductionError } from "../domain/production-workflow.ts";
import { ClientRequestError } from "../domain/errors.ts";
import { RevisionConflict } from "./production-database.ts";
import { isForbidden, isUnauthorized } from "./request-errors.ts";
import type { Platform } from "../domain/platform.ts";

const MAX_PRODUCTION_JSON_BYTES = 5 * 1024 * 1024;
const DEFAULT_UNAVAILABLE_MESSAGE =
  "La sauvegarde durable est indisponible. Ton brouillon est conservé ; réessaie après le rétablissement du serveur.";

export type ProductionFailureOptions = {
  unavailableMessage?: string;
};
export function assertProductionOrigin(request: Request) {
  const origin = request.headers.get("origin");
  if (
    request.headers.get("sec-fetch-site") === "cross-site" ||
    (origin && origin !== new URL(request.url).origin)
  ) {
    throw new ProductionError(
      "Cette écriture doit provenir de l’interface du projet.",
      403,
    );
  }
}

export function assertSameOriginProductionRequest(request: Request) {
  assertProductionOrigin(request);
  if (request.headers.get("origin") !== new URL(request.url).origin) {
    throw new ProductionError(
      "Cette écriture doit provenir de l’interface du projet.",
      403,
    );
  }
}
export function productionResponse(
  data: Record<string, unknown>,
  status = 200,
) {
  return Response.json(
    { ...data, persistence: { backend: "d1", durable: true } },
    { status, headers: { "Cache-Control": "no-store" } },
  );
}
export function productionFailure(
  error: unknown,
  options: ProductionFailureOptions = {},
) {
  if (isUnauthorized(error))
    return Response.json(
      { error: "Authentification requise." },
      { status: 401 },
    );
  if (isForbidden(error))
    return Response.json(
      { error: "Accès refusé : utilisateur non autorisé." },
      { status: 403 },
    );
  if (error instanceof RevisionConflict)
    return Response.json(
      { error: error.message, current: error.current },
      { status: 409 },
    );
  if (error instanceof ProductionError)
    return Response.json({ error: error.message }, { status: error.status });
  if (error instanceof ClientRequestError)
    return Response.json({ error: error.message }, { status: error.status });
  if (error instanceof SyntaxError)
    return Response.json(
      { error: "Le document n’est pas un JSON valide." },
      { status: 400 },
    );
  return Response.json(
    {
      error: options.unavailableMessage?.trim() || DEFAULT_UNAVAILABLE_MESSAGE,
    },
    { status: 503 },
  );
}
export type ReadProductionRequestTextOptions = {
  maxBytes?: number;
  tooLargeMessage?: string;
};

export async function readProductionRequestText(
  request: Request,
  options: ReadProductionRequestTextOptions = {},
): Promise<string> {
  const maxBytes = options.maxBytes ?? MAX_PRODUCTION_JSON_BYTES;
  const tooLargeMessage = options.tooLargeMessage?.trim() || "Document trop volumineux.";
  if (!Number.isSafeInteger(maxBytes) || maxBytes < 0) {
    throw new Error("La limite du corps de requête est invalide.");
  }
  const declaredLength = Number(request.headers.get("content-length"));
  if (Number.isFinite(declaredLength) && declaredLength > maxBytes) {
    throw new ProductionError(tooLargeMessage, 413);
  }
  const text = await readProductionRequestTextBody(request, maxBytes, tooLargeMessage);
  return text;
}

export async function readProductionJsonObject(
  request: Request,
  options: ReadProductionRequestTextOptions = {},
): Promise<Record<string, unknown>> {
  assertProductionOrigin(request);
  const text = await readProductionRequestText(request, options);
  const body: unknown = JSON.parse(text);
  if (!body || typeof body !== "object" || Array.isArray(body))
    throw new ProductionError("Corps JSON invalide.");
  return body as Record<string, unknown>;
}

/**
 * @deprecated Use readProductionJsonObject and validate the fields at the route boundary.
 * Existing routes rely on the implicit JSON.parse `any` contract while they are migrated.
 */
/* eslint-disable @typescript-eslint/no-explicit-any -- Preserves the existing untyped contract only for deprecated callers. */
export async function readProductionJson(request: Request): Promise<Record<string, any>> {
  return (await readProductionJsonObject(request)) as Record<string, any>;
}
/* eslint-enable @typescript-eslint/no-explicit-any */

async function readProductionRequestTextBody(
  request: Request,
  maxBytes: number,
  tooLargeMessage: string,
): Promise<string> {
  const reader = request.body?.getReader();
  if (!reader) return "";

  const decoder = new TextDecoder("utf-8", { fatal: true });
  const text: string[] = [];
  let totalBytes = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      if (value.byteLength > maxBytes - totalBytes) {
        void reader.cancel().catch(() => undefined);
        throw new ProductionError(tooLargeMessage, 413);
      }
      totalBytes += value.byteLength;
      text.push(decodeUtf8(decoder, value, true));
    }
    text.push(decodeUtf8(decoder));
    return text.join("");
  } finally {
    reader.releaseLock();
  }
}

function decodeUtf8(decoder: TextDecoder, input?: Uint8Array, stream = false): string {
  try {
    return decoder.decode(input, { stream });
  } catch {
    throw new ProductionError("Le document JSON doit être encodé en UTF-8 valide.");
  }
}

export function optionalStringArray(
  value: unknown,
  field: string,
  maxItems = 100,
): string[] {
  if (value === undefined) return [];
  if (
    !Array.isArray(value) ||
    value.length > maxItems ||
    !value.every((item): item is string => typeof item === "string" && Boolean(item.trim()))
  ) {
    throw new ClientRequestError(
      `Le champ ${field} doit contenir au maximum ${maxItems} texte(s) non vide(s).`,
    );
  }
  return [...new Set(value.map((item) => item.trim()))];
}

export function readPlatform(value: unknown): Platform {
  if (value === undefined) return "youtube";
  if (value === "youtube" || value === "tiktok") return value;
  throw new ClientRequestError("La plateforme demandée n’est pas prise en charge.");
}
