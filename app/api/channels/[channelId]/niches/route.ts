import {
  linkNicheToChannel,
  listChannelNicheLinks,
  normalizeNicheRole,
  normalizePlatform,
  setChannelNiches,
  unlinkNicheFromChannel,
  type ChannelNicheLinkInput,
} from "../../../../lib/channel-niches";
import { assertProductionOrigin } from "../../../../server/production-http";
import { isUnauthorized, requireRequestUser } from "../../../../server/request-user";

export const dynamic = "force-dynamic";

type RouteContext = { params: Promise<{ channelId: string }> };

function readPlatform(request: Request) {
  return normalizePlatform(new URL(request.url).searchParams.get("platform"));
}

export async function GET(request: Request, context: RouteContext) {
  try {
    const user = await requireRequestUser();
    const { channelId } = await context.params;
    const platform = readPlatform(request);
    const links = await listChannelNicheLinks(user.userId, { channelId, platform });
    return Response.json({ channelId, platform, links });
  } catch (error) {
    if (isUnauthorized(error)) {
      return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    }
    return Response.json({ error: "Les niches de la chaîne sont indisponibles." }, { status: 500 });
  }
}

export async function POST(request: Request, context: RouteContext) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const { channelId } = await context.params;
    const platform = readPlatform(request);
    const body = await request.json() as {
      nicheId?: unknown;
      role?: unknown;
      sharePct?: unknown;
      isPrimary?: unknown;
      notes?: unknown;
    };
    if (typeof body.nicheId !== "string" || !body.nicheId.trim()) {
      return Response.json({ error: "nicheId requis" }, { status: 400 });
    }
    const links = await linkNicheToChannel(
      user.userId,
      channelId,
      {
        nicheId: body.nicheId,
        role: normalizeNicheRole(body.role),
        sharePct: typeof body.sharePct === "number" ? body.sharePct : undefined,
        isPrimary: typeof body.isPrimary === "boolean" ? body.isPrimary : undefined,
        notes: typeof body.notes === "string" ? body.notes : undefined,
      },
      platform,
    );
    return Response.json({ channelId, platform, links }, { status: 201 });
  } catch (error) {
    if (isUnauthorized(error)) {
      return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    }
    const message = error instanceof Error ? error.message : "La liaison de la niche a échoué.";
    return Response.json({ error: message }, { status: 400 });
  }
}

export async function PUT(request: Request, context: RouteContext) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const { channelId } = await context.params;
    const platform = readPlatform(request);
    const body = await request.json() as { links?: unknown; niches?: unknown };
    const rawItems = Array.isArray(body.links)
      ? body.links
      : Array.isArray(body.niches)
        ? body.niches
        : null;
    if (!rawItems) {
      return Response.json({ error: "links requis (tableau)" }, { status: 400 });
    }
    const items: ChannelNicheLinkInput[] = rawItems.flatMap((entry) => {
      if (!entry || typeof entry !== "object") return [];
      const row = entry as Record<string, unknown>;
      if (typeof row.nicheId !== "string" || !row.nicheId.trim()) return [];
      return [{
        nicheId: row.nicheId,
        role: normalizeNicheRole(row.role),
        sharePct: typeof row.sharePct === "number" ? row.sharePct : undefined,
        isPrimary: typeof row.isPrimary === "boolean" ? row.isPrimary : undefined,
        notes: typeof row.notes === "string" ? row.notes : undefined,
      }];
    });
    const links = await setChannelNiches(user.userId, channelId, items, platform);
    return Response.json({ channelId, platform, links });
  } catch (error) {
    if (isUnauthorized(error)) {
      return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    }
    const message = error instanceof Error ? error.message : "La mise à jour des niches a échoué.";
    return Response.json({ error: message }, { status: 400 });
  }
}

export async function DELETE(request: Request, context: RouteContext) {
  try {
    assertProductionOrigin(request);
    const user = await requireRequestUser();
    const { channelId } = await context.params;
    const url = new URL(request.url);
    const platform = normalizePlatform(url.searchParams.get("platform"));
    let nicheId = url.searchParams.get("nicheId")?.trim() || "";
    if (!nicheId) {
      const body = await request.json().catch(() => null) as { nicheId?: unknown } | null;
      if (body && typeof body.nicheId === "string") {
        nicheId = body.nicheId.trim();
      }
    }
    if (!nicheId) {
      return Response.json({ error: "nicheId requis" }, { status: 400 });
    }
    const links = await unlinkNicheFromChannel(user.userId, channelId, nicheId, platform);
    return Response.json({ channelId, platform, links });
  } catch (error) {
    if (isUnauthorized(error)) {
      return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    }
    const message = error instanceof Error ? error.message : "Le déliage de la niche a échoué.";
    return Response.json({ error: message }, { status: 400 });
  }
}
