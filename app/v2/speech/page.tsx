import type { Metadata } from "next";
import CapCutSpeechStudio from "../../components/capcut-speech-studio";
import V2WorkspaceShell from "../../components/v2-workspace-shell";
import { requireChatGPTUser } from "../../chatgpt-auth";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Paroles + humains · Studio V2",
  description: "Ancien module local pour analyser les paroles et préparer les pistes CapCut.",
};

export default async function V2SpeechPage() {
  await requireChatGPTUser("/v2/speech");
  return <V2WorkspaceShell activeModule="speech" breadcrumb="PAROLES + HUMAINS" caption="Ancien module conservé pour analyser les rushs et préparer CapCut localement." projectName="Nettoyage CapCut" sourceName="Projet local à sélectionner"><CapCutSpeechStudio /></V2WorkspaceShell>;
}
