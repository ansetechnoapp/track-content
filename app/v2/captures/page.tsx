import type { Metadata } from "next";
import VideoCapture from "../../components/video-capture";
import V2WorkspaceShell from "../../components/v2-workspace-shell";
import { requireChatGPTUser } from "../../chatgpt-auth";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Brief vidéo IA · Studio V2",
  description: "Créer localement des planches-contact pour obtenir un angle éditorial et un brief de montage vidéo.",
};

export default async function V2CapturesPage() {
  await requireChatGPTUser("/v2/captures");
  return <V2WorkspaceShell activeModule="captures" breadcrumb="BRIEF VIDÉO IA" caption="Regrouper le rush en planches lisibles avant de définir l’expérience du spectateur." projectName="Brief vidéo IA" sourceName="Aucun rush sélectionné"><VideoCapture /></V2WorkspaceShell>;
}
