import type { ContentProductionProject } from "../domain/content-production";
import type { CapCutInventory } from "../store/api";
import type { SidebarStatus } from "./studio-shell-configuration";
import ProductionSyncStatus from "./production-sync-status";
import StudioProjectSelector from "./studio-project-selector";

type Props = {
  workspace: "content" | "tools";
  label: string;
  projects: ContentProductionProject[];
  projectActionsEnabled: boolean;
  activeProjectId: string;
  capcutInventory?: CapCutInventory;
  status: SidebarStatus;
  capcutDeletionNotice: string;
  memoryModeActive?: boolean;
  theme: "light" | "dark";
  onSelectProject: (projectId: string) => void;
  onManageProjects: () => void;
  onCreateProject: () => void;
  onToggleTheme: () => void;
};

export default function StudioShellHeader({
  workspace,
  label,
  projects,
  projectActionsEnabled,
  activeProjectId,
  capcutInventory,
  status,
  capcutDeletionNotice,
  memoryModeActive = false,
  theme,
  onSelectProject,
  onManageProjects,
  onCreateProject,
  onToggleTheme,
}: Props) {
  return (
    <header className="studio-globalbar">
      <div className="studio-breadcrumb"><span>TRACK CONTENT</span><b>/</b><strong>{label}</strong></div>
      <div className="studio-global-actions">
        {workspace === "tools" && projectActionsEnabled ? <button
          type="button"
          className="studio-new-project-button"
          onClick={onCreateProject}
          title="Créer un nouveau projet Studio"
        >
          <span aria-hidden="true">＋</span>
          Nouveau projet
        </button> : null}
        {projectActionsEnabled ? <StudioProjectSelector
          projects={projects}
          activeProjectId={activeProjectId}
          capcutInventory={capcutInventory}
          onSelect={onSelectProject}
          onManage={onManageProjects}
        /> : null}
        {status.tone === "remote" ? <span className="studio-sync-status studio-sync-remote"><i />Source distante à vérifier</span> : null}
        {memoryModeActive ? <span className="studio-sync-status studio-sync-remote" role="status"><i />MODE MÉMOIRE (non persistant)</span> : null}
        {capcutDeletionNotice ? <span className="studio-sync-status studio-sync-capcut-deletion" role="status"><i />{capcutDeletionNotice}</span> : null}
        <ProductionSyncStatus compact inline />
        <button
          type="button"
          className="studio-theme-toggle"
          onClick={onToggleTheme}
          aria-label={theme === "light" ? "Activer le mode sombre" : "Activer le mode clair"}
          aria-pressed={theme === "dark"}
          title={theme === "light" ? "Mode sombre" : "Mode clair"}
        >
          <span aria-hidden="true">{theme === "light" ? "☾" : "☀"}</span>
          <small>{theme === "light" ? "Sombre" : "Clair"}</small>
        </button>
        <span className="studio-avatar">K</span>
      </div>
    </header>
  );
}
