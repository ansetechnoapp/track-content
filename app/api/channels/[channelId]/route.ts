import { getTrackedChannel, removeTrackedChannel, updateTrackedChannel } from "../../../lib/tracked-channels";
import type { Platform } from "../../../domain/platform";
import { isUnauthorized, requireRequestUser } from "../../../server/request-user";
import { assertProductionOrigin } from "../../../server/production-http";

export const dynamic = "force-dynamic";

type RouteContext = { params: Promise<{ channelId: string }> };

function readPlatform(request: Request): Platform {
  return new URL(request.url).searchParams.get("platform") === "tiktok" ? "tiktok" : "youtube";
}

export async function GET(request: Request, context: RouteContext) {
  try {
    const user = await requireRequestUser();
    const { channelId } = await context.params;
    const channel = await getTrackedChannel(user.userId, channelId, readPlatform(request));
    return channel ? Response.json({ channel }) : Response.json({ error: "Chaîne introuvable." }, { status: 404 });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "La chaîne est indisponible." }, { status: 500 });
  }
}

export async function PATCH(request: Request, context: RouteContext) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const { channelId } = await context.params;
    const body = await request.json() as {
      channelName?: unknown;
      groupName?: unknown;
      notes?: unknown;
      tags?: unknown;
      enabled?: unknown;
    };
    const channel = await updateTrackedChannel(user.userId, channelId, {
      channelName: typeof body.channelName === "string" ? body.channelName.trim() : undefined,
      groupName: typeof body.groupName === "string" ? body.groupName.trim() || null : body.groupName === null ? null : undefined,
      notes: typeof body.notes === "string" ? body.notes.trim() || null : body.notes === null ? null : undefined,
      tags: Array.isArray(body.tags) ? body.tags.filter((tag): tag is string => typeof tag === "string").slice(0, 20) : undefined,
      enabled: typeof body.enabled === "boolean" ? body.enabled : undefined,
    }, readPlatform(request));
    return channel ? Response.json({ channel }) : Response.json({ error: "Chaîne introuvable." }, { status: 404 });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: error instanceof Error ? error.message : "La modification a échoué." }, { status: 400 });
  }
}

export async function DELETE(request: Request, context: RouteContext) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const { channelId } = await context.params;
    const removed = await removeTrackedChannel(user.userId, channelId, readPlatform(request));
    return removed ? Response.json({ ok: true }) : Response.json({ error: "Chaîne introuvable." }, { status: 404 });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "La suppression a échoué." }, { status: 500 });
  }
}
