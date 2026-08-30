import type { Metadata } from "next";
import DolaOperationsDeck from "../../../components/dola-operations-deck";
import { requireChatGPTUser } from "../../../chatgpt-auth";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Laboratoire de validation · AI Operations Deck",
  description: "Comparer deux clips d’une plateforme IA localement, conserver une preuve et préparer un pack CapCut.",
};

export default async function DolaValidationPage() {
  await requireChatGPTUser("/v2/dola/validation");
  return <DolaOperationsDeck view="validation" />;
}
