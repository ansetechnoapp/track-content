import type { Metadata } from "next";
import { Suspense } from "react";
import { requireChatGPTUser } from "../chatgpt-auth";
import UnifiedStudioShell from "../components/unified-studio-shell";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Track Content Studio",
  description: "Un studio local pour transformer une idée en contenu vidéo traçable.",
  robots: { index: false, follow: false },
};

function StudioLoading() {
  return (
    <main className="studio-loading">
      <p>Ouverture du studio commun…</p>
    </main>
  );
}

export default async function StudioPage() {
  await requireChatGPTUser("/studio");
  return (
    <Suspense fallback={<StudioLoading />}>
      <UnifiedStudioShell />
    </Suspense>
  );
}

