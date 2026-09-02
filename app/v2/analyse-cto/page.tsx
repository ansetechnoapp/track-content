import type { Metadata } from "next";
import CtoAuditReport from "../../components/cto-audit-report";
import { requireChatGPTUser } from "../../chatgpt-auth";
import "./report.css";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Analyse CTO · Arbre de pensée, Studio et Deck",
  description: "Diagnostic et architecture pour faire communiquer idées, scènes, prompts, clips et validations.",
  robots: { index: false, follow: false },
};

export default async function CtoAnalysisPage() {
  await requireChatGPTUser("/v2/analyse-cto");
  return <CtoAuditReport />;
}
