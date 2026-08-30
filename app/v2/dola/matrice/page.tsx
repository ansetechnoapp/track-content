import type { Metadata } from "next";
import DolaOperationsDeck from "../../../components/dola-operations-deck";
import { requireChatGPTUser } from "../../../chatgpt-auth";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Matrice de production · AI Operations Deck",
  description: "Matrice locale des scènes, variantes et statuts par plateforme IA, avec actions manuelles.",
};

export default async function DolaMatrixPage() {
  await requireChatGPTUser("/v2/dola/matrice");
  return <DolaOperationsDeck view="matrix" />;
}
