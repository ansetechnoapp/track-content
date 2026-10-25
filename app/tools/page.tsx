import type { Metadata } from "next";
import { Suspense } from "react";
import { requireChatGPTUser } from "../chatgpt-auth";
import UnifiedStudioShell from "../components/unified-studio-shell";
import { TOOLS_BACKGROUND_STARTUP_SCRIPT } from "../features/studio/tools-background-startup";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Outils · Track Content Studio",
  description: "Un espace local séparé pour les outils de préparation vidéo et CapCut.",
  robots: { index: false, follow: false },
};

function ToolsLoading() {
  return (
    <main className="studio-loading">
      <p>Ouverture de l’espace outils…</p>
    </main>
  );
}

type SearchParams = Record<string, string | string[] | undefined>;

function toolsReturnPath(searchParams: SearchParams): string {
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(searchParams)) {
    for (const item of Array.isArray(value) ? value : [value]) {
      if (typeof item === "string") params.append(key, item);
    }
  }
  const query = params.toString();
  return query ? `/tools?${query}` : "/tools";
}

export default async function ToolsPage({ searchParams }: { searchParams?: Promise<SearchParams> }) {
  const resolvedSearchParams = searchParams ? await searchParams : {};
  const user = await requireChatGPTUser(toolsReturnPath(resolvedSearchParams));
  return (
    <>
      <script dangerouslySetInnerHTML={{ __html: TOOLS_BACKGROUND_STARTUP_SCRIPT }} />
      <Suspense fallback={<ToolsLoading />}>
        <UnifiedStudioShell workspace="tools" authenticatedOwnerKey={user.userId} />
      </Suspense>
    </>
  );
}
