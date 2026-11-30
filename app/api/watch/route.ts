import { getCronHealthSummary } from "../../lib/cron-runs";
import { listTrackedChannels } from "../../lib/tracked-channels";
import { isForbidden, isUnauthorized, requireRequestUser } from "../../server/request-user";

export const dynamic = "force-dynamic";

export async function GET() {
  try {
    const user = await requireRequestUser();
    const [channels, cronHealth] = await Promise.all([
      listTrackedChannels(user.userId),
      getCronHealthSummary(),
    ]);
    return Response.json({
      schedule: { cron: "0 6 * * *", timezone: "UTC", localTime: "07:00 Africa/Porto-Novo" },
      channels,
      cronHealth,
    });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    if (isForbidden(error)) return Response.json({ error: "Accès refusé : utilisateur non autorisé." }, { status: 403 });
    return Response.json({ error: "Le suivi est indisponible." }, { status: 500 });
  }
}
