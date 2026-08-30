import type { ReactNode } from "react";
import V2Sidebar, { type V2Module } from "./v2-sidebar";

type V2WorkspaceShellProps = {
  activeModule: V2Module;
  breadcrumb: string;
  caption: string;
  projectName: string;
  sourceName: string;
  children: ReactNode;
};

export default function V2WorkspaceShell({ activeModule, breadcrumb, caption, projectName, sourceName, children }: V2WorkspaceShellProps) {
  return <main className="ccs-shell">
    <V2Sidebar activeModule={activeModule} projectName={projectName} sourceName={sourceName} statusTitle="Traitement local" statusDetail="Aucun envoi externe." />
    <section className="ccs-content">
      <header className="ccs-topbar"><div><span className="ccs-breadcrumb">STUDIO V2 <b>/</b> {breadcrumb}</span><small>{caption}</small></div><div className="ccs-topbar-right"><span className="ccs-version-pill">V2 · LOCAL</span><a className="ccs-version-switch-button" href="/v1">Ouvrir V1 <span aria-hidden="true">←</span></a><span className="ccs-avatar">K</span></div></header>
      <div className="ccs-page">{children}</div>
    </section>
  </main>;
}
