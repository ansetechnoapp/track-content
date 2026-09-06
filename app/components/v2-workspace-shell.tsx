"use client";

import { createContext, type ReactNode, useCallback, useContext, useMemo, useState } from "react";
import V2Sidebar, { type V2Module } from "./v2-sidebar";

type V2WorkspaceShellProps = {
  activeModule: V2Module;
  breadcrumb: string;
  caption: string;
  projectName: string;
  sourceName: string;
  children: ReactNode;
};

type V2ProjectContextState = {
  projectName: string;
  sourceName: string;
};

type V2ProjectContextValue = {
  setProjectContext: (context: V2ProjectContextState) => void;
};

const noopProjectContext: V2ProjectContextValue = { setProjectContext: () => undefined };
const V2ProjectContext = createContext<V2ProjectContextValue>(noopProjectContext);

export function useV2ProjectContext() {
  return useContext(V2ProjectContext);
}

export default function V2WorkspaceShell({ activeModule, breadcrumb, caption, projectName, sourceName, children }: V2WorkspaceShellProps) {
  const [activeProject, setActiveProject] = useState<V2ProjectContextState>({ projectName, sourceName });
  const setProjectContext = useCallback((nextContext: V2ProjectContextState) => {
    setActiveProject((current) => current.projectName === nextContext.projectName && current.sourceName === nextContext.sourceName ? current : nextContext);
  }, []);
  const contextValue = useMemo(() => ({ setProjectContext }), [setProjectContext]);

  return <V2ProjectContext.Provider value={contextValue}>
    <main className="ccs-shell">
    <V2Sidebar activeModule={activeModule} projectName={activeProject.projectName} sourceName={activeProject.sourceName} statusTitle="Traitement local" statusDetail="Médias traités localement" />
      <section className="ccs-content">
        <header className="ccs-topbar"><div><span className="ccs-breadcrumb">STUDIO V2 <b>/</b> {breadcrumb}</span><small>{caption}</small></div><div className="ccs-topbar-right"><span className="ccs-version-pill">V2 · LOCAL</span><a className="ccs-version-switch-button" href="/v1">Ouvrir V1 <span aria-hidden="true">←</span></a><span className="ccs-avatar">K</span></div></header>
        <div className="ccs-page">{children}</div>
      </section>
    </main>
  </V2ProjectContext.Provider>;
}
