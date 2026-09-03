import type { Metadata } from "next";
import { redirectLegacy } from "../studio/legacy-redirect";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Content Atlas · V4",
  description:
    "Canvas local pour relier pensées, sources, prompts, images, vidéos, variantes et production.",
};

export default async function V4Home({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("atlas", searchParams);
}
