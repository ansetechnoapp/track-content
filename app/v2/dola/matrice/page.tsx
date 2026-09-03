import type { Metadata } from "next";
import { redirectLegacy } from "../../../studio/legacy-redirect";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Matrice de production · AI Operations Deck",
  description: "Matrice locale des scènes, variantes et statuts par plateforme IA, avec actions manuelles.",
};

export default async function DolaMatrixPage({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("operations", searchParams, { view: "matrix" });
}
