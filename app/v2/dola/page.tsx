import type { Metadata } from "next";
import DolaOperationsDeck from "../../components/dola-operations-deck";
import { requireChatGPTUser } from "../../chatgpt-auth";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "AI Operations Deck · Cockpit",
  description: "Cockpit local pour coordonner manuellement plusieurs plateformes IA et préparer les médias pour CapCut.",
};

export default async function DolaCockpitPage() {
  await requireChatGPTUser("/v2/dola");
  return <DolaOperationsDeck view="cockpit" />;
}
