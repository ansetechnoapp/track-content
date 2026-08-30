import TrackDashboard from "../components/track-dashboard";
import { requireChatGPTUser } from "../chatgpt-auth";

export const dynamic = "force-dynamic";

export default async function V1Home() {
  await requireChatGPTUser("/v1");
  return <TrackDashboard basePath="/v1" />;
}
