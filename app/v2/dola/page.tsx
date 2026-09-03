import type { Metadata } from "next";
import { redirectLegacy } from "../../studio/legacy-redirect";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "AI Operations Deck · Cockpit",
  description: "Cockpit local pour coordonner manuellement plusieurs plateformes IA et préparer les médias pour CapCut.",
};

export default async function DolaCockpitPage({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("operations", searchParams, { view: "cockpit" });
}
