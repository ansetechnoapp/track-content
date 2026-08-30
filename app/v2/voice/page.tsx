import type { Metadata } from "next";
import VoicePolishPanel from "../../components/voice-polish-panel";
import V2WorkspaceShell from "../../components/v2-workspace-shell";
import { requireChatGPTUser } from "../../chatgpt-auth";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Nettoyage voix off · Studio V2",
  description: "Nettoyer localement une narration avant son utilisation dans CapCut.",
};

export default async function V2VoicePage() {
  await requireChatGPTUser("/v2/voice");
  return <V2WorkspaceShell activeModule="voice" breadcrumb="NETTOYAGE VOIX OFF" caption="Traiter et écouter la narration avant de la placer dans CapCut." projectName="Narration locale" sourceName="Aucun fichier audio sélectionné"><VoicePolishPanel /></V2WorkspaceShell>;
}
