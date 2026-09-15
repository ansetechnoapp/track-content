import type { Metadata } from "next";
import { requireChatGPTUser } from "../chatgpt-auth";
import { redirect } from "next/navigation";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Track Content Studio",
  description: "Un studio local pour transformer une idée en contenu vidéo traçable.",
  robots: { index: false, follow: false },
};

export default async function StudioPage() {
  await requireChatGPTUser("/studio");
  redirect("/tools");
}
