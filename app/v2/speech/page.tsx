import type { Metadata } from "next";
import CapCutSpeechStudio from "../../components/capcut-speech-studio";
import { requireChatGPTUser } from "../../chatgpt-auth";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Paroles + humains · Studio V2",
  description: "Ancien module local pour analyser les paroles et préparer les pistes CapCut.",
};

export default async function V2SpeechPage() {
  await requireChatGPTUser("/v2/speech");
  return <CapCutSpeechStudio />;
}
