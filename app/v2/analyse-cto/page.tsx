import type { Metadata } from "next";
import { redirectLegacy } from "../../studio/legacy-redirect";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Analyse CTO · Arbre de pensée, Studio et Deck",
  description: "Diagnostic et architecture pour faire communiquer idées, scènes, prompts, clips et validations.",
  robots: { index: false, follow: false },
};

export default async function CtoAnalysisPage({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("tools", searchParams, { tool: "analyse-cto" });
}
