import type { Metadata } from "next";
import ContentProductionStudio from "../components/content-production-studio";
import V2WorkspaceShell from "../components/v2-workspace-shell";
import { requireChatGPTUser } from "../chatgpt-auth";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Content Production Studio · V2",
  description: "Canvas local pour relier idée, niche, prompts, assets, animation vidéo, voix, CapCut et publication.",
};

export default async function V2Home() {
  await requireChatGPTUser("/v2");
  return <V2WorkspaceShell activeModule="production" breadcrumb="CONTENT PRODUCTION STUDIO" caption="Relier l’idée, la création visuelle, la validation humaine et le montage final dans un seul parcours." projectName="Maquette d'une maison de luxe · 60 secondes" sourceName="Création originale · maquette architecturale"><ContentProductionStudio /></V2WorkspaceShell>;
}
