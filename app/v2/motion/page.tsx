import type { Metadata } from "next";
import MotionStudio from "../../components/motion-studio";
import { requireChatGPTUser } from "../../chatgpt-auth";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Motion Studio · Design System",
  description: "Créer, prévisualiser et exporter des animations motion design localement, sans abonnement ni token.",
};

export default async function V2MotionPage() {
  await requireChatGPTUser("/v2/motion");
  // Motion Studio is deliberately a full-screen workspace: the reference tool
  // has its own chrome, library, canvas and inspector. Keeping the route under
  // /v2 preserves the product area without wrapping the tool in the V2 shell.
  return <main className="motion-studio-page"><MotionStudio /></main>;
}
