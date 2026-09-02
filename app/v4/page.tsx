import type { Metadata } from "next";
import { requireChatGPTUser } from "../chatgpt-auth";
import ContentAtlasV4 from "./content-atlas-v4";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Content Atlas · V4",
  description:
    "Canvas local pour relier pensées, sources, prompts, images, vidéos, variantes et production.",
};

export default async function V4Home() {
  await requireChatGPTUser("/v4");
  return <ContentAtlasV4 />;
}
