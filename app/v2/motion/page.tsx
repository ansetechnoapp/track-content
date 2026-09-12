import type { Metadata } from "next";
import { redirectLegacy } from "../../studio/legacy-redirect";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Motion Studio · Design System",
  description: "Créer, prévisualiser et exporter des animations motion design localement, sans abonnement ni token.",
};

export default async function V2MotionPage({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("tools", searchParams, { tool: "motion" });
}
