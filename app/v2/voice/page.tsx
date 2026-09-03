import type { Metadata } from "next";
import { redirectLegacy } from "../../studio/legacy-redirect";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Nettoyage voix off · Studio V2",
  description: "Nettoyer localement une narration avant son utilisation dans CapCut.",
};

export default async function V2VoicePage({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("tools", searchParams, { tool: "voice" });
}
