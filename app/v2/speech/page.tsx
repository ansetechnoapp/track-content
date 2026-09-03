import type { Metadata } from "next";
import { redirectLegacy } from "../../studio/legacy-redirect";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Paroles + humains · Studio V2",
  description: "Ancien module local pour analyser les paroles et préparer les pistes CapCut.",
};

export default async function V2SpeechPage({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("tools", searchParams, { tool: "speech" });
}
