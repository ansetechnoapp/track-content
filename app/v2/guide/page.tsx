import { redirectLegacy } from "../../studio/legacy-redirect";
export const dynamic = "force-dynamic";
export default async function ProductionGuide({ searchParams }: { searchParams?: Promise<Record<string, string | string[] | undefined>> }) {
  return redirectLegacy("tools", searchParams, { tool: "guide" });
}
