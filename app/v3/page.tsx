import type { Metadata } from "next";
import { redirectLegacy } from "../studio/legacy-redirect";

export const dynamic = "force-dynamic";

export const metadata: Metadata = {
  title: "Arbre de pensée de contenu · V3",
  description: "Relier pensées, sources, chaînes, analyses, variantes et apprentissages dans un espace éditorial local.",
};

export default async function V3Home({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("idea", searchParams);
}
