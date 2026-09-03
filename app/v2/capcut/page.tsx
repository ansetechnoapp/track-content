import type { Metadata } from "next";
import { redirectLegacy } from "../../studio/legacy-redirect";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Control Room CapCut · Studio V2",
  description: "Auditer localement les pistes CapCut, les raccords et les transitions avant écriture.",
};

export default async function V2CapcutPage({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("tools", searchParams, { tool: "capcut" });
}
