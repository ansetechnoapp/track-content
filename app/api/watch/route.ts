import { listTrackedChannels } from "../../lib/tracked-channels";
import { isUnauthorized, requireRequestUser } from "../../server/request-user";

export const dynamic = "force-dynamic";

export async function GET() {
  try {
    const user = await requireRequestUser();
    return Response.json({
      schedule: { cron: "0 6 * * *", timezone: "UTC", localTime: "07:00 Africa/Porto-Novo" },
      channels: await listTrackedChannels(user.userId),
    });
  } catch (error) {
    if (isUnauthorized(error)) return Response.json({ error: "Authentification requise pour accéder à cet espace." }, { status: 401 });
    return Response.json({ error: "Le suivi est indisponible." }, { status: 500 });
  }
}
