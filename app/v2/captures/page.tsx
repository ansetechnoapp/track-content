import type { Metadata } from "next";
import { redirectLegacy } from "../../studio/legacy-redirect";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Brief vidéo IA · Studio V2",
  description: "Créer localement des planches-contact pour obtenir un angle éditorial et un brief de montage vidéo.",
};

export default async function V2CapturesPage({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("tools", searchParams, { tool: "captures" });
}
