import type { Metadata } from "next";
import { redirectLegacy } from "../../../studio/legacy-redirect";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Laboratoire de validation · AI Operations Deck",
  description: "Comparer deux clips d’une plateforme IA localement, conserver une preuve et préparer un pack CapCut.",
};

export default async function DolaValidationPage({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("operations", searchParams, { view: "validation" });
}
