import type { Metadata } from "next";
import { redirectLegacy } from "../studio/legacy-redirect";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Content Production Studio · V2",
  description: "Canvas local pour relier idée, niche, prompts, assets, animation vidéo, voix, CapCut et publication.",
};

export default async function V2Home({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("production", searchParams);
}
