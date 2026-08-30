import type { Metadata } from "next";
import CapCutControlRoom from "../../components/capcut-control-room";
import V2WorkspaceShell from "../../components/v2-workspace-shell";
import { requireChatGPTUser } from "../../chatgpt-auth";

export const dynamic = "force-dynamic";
export const metadata: Metadata = {
  title: "Control Room CapCut · Studio V2",
  description: "Auditer localement les pistes CapCut, les raccords et les transitions avant écriture.",
};

export default async function V2CapcutPage() {
  await requireChatGPTUser("/v2/capcut");
  return <V2WorkspaceShell activeModule="capcut" breadcrumb="CONTROL ROOM CAPCUT" caption="Auditer, comprendre et piloter le brouillon local sans envoyer les médias ailleurs." projectName="CapCut Control Room" sourceName="Projet local à sélectionner"><CapCutControlRoom /></V2WorkspaceShell>;
}
