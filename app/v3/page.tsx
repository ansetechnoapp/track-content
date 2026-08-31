import type { Metadata } from "next";
import ContentThoughtTreeV3 from "../components/content-thought-tree-v3";
import { requireChatGPTUser } from "../chatgpt-auth";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Arbre de pensée de contenu · V3",
  description: "Relier pensées, sources, chaînes, analyses, variantes et apprentissages dans un espace éditorial local.",
};

export default async function V3Home() {
  await requireChatGPTUser("/v3");
  return <ContentThoughtTreeV3 />;
}
