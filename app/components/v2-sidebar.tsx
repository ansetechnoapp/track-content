export type V2Module = "production" | "speech" | "captures" | "voice" | "capcut" | "motion" | "dola";
type LocalState = "checking" | "ready" | "offline";

type V2SidebarProps = {
  activeModule: V2Module;
  projectName: string;
  sourceName: string;
  localState?: LocalState;
  statusTitle?: string;
  statusDetail?: string;
};

const modules: Array<{ key: V2Module; href: string; icon: string; title: string; detail: string }> = [
  { key: "production", href: "/v2", icon: "⌘", title: "Production Studio", detail: "Canvas idée → publication" },
  { key: "speech", href: "/v2/speech", icon: "◌", title: "Paroles + humains", detail: "Ancien module CapCut" },
  { key: "captures", href: "/v2/captures", icon: "▦", title: "Brief vidéo IA", detail: "Angle, rythme et plans" },
  { key: "voice", href: "/v2/voice", icon: "⌁", title: "Nettoyage voix off", detail: "Préparer la narration" },
  { key: "capcut", href: "/v2/capcut", icon: "✦", title: "Control Room CapCut", detail: "Pistes, raccords, transitions" },
  { key: "motion", href: "/v2/motion", icon: "✳", title: "Motion Studio", detail: "Animations prêtes à monter" },
  { key: "dola", href: "/v2/dola", icon: "◫", title: "AI Operations Deck", detail: "Plateformes, file et validation" },
];

export default function V2Sidebar({ activeModule, projectName, sourceName, localState = "ready", statusTitle, statusDetail }: V2SidebarProps) {
  const defaultStatusTitle = localState === "ready" ? "Moteur local prêt" : localState === "checking" ? "Vérification locale" : "Moteur à démarrer";
  const defaultStatusDetail = localState === "ready" ? "Traitement sans service externe." : localState === "checking" ? "Lecture de la session." : "Lance le projet local.";
  return <aside className="ccs-sidebar">
    <div className="ccs-brand"><span className="ccs-brand-mark">◒</span><div><strong>TRACK / CAPCUT</strong><small>STUDIO V2</small></div></div>
    <div className="ccs-project-card"><span>PROJET VIDÉO ACTIF</span><strong>{projectName}</strong><small>{sourceName}</small></div>
    <nav className="ccs-module-nav" aria-label="Modules du Studio V2">
      <span className="ccs-sidebar-label">MODULES V2</span>
      {modules.map((module) => <a key={module.key} className={`ccs-module-link ${activeModule === module.key ? "active" : ""}`} href={module.href} aria-current={activeModule === module.key ? "page" : undefined}>
        <span className="ccs-module-link-icon" aria-hidden="true">{module.icon}</span><span><strong>{module.title}</strong><small>{module.detail}</small></span><i aria-hidden="true">{activeModule === module.key ? "●" : ""}</i>
      </a>)}
    </nav>
    <a className="ccs-module-link" href="/v3"><span className="ccs-module-link-icon" aria-hidden="true">✎</span><span><strong>Arbre de pensée</strong><small>Capturer et organiser les idées</small></span></a>
    <a className="ccs-module-link" href="/v4"><span className="ccs-module-link-icon" aria-hidden="true">◇</span><span><strong>Content Atlas V4</strong><small>Canvas multimédia spatial</small></span></a>
    <a className="ccs-module-link" href="/v2/analyse-cto"><span className="ccs-module-link-icon" aria-hidden="true">↔</span><span><strong>Analyse CTO</strong><small>Relier idée, Studio et Deck</small></span></a>
    <div className="ccs-sidebar-spacer" />
    <div className={`ccs-engine-status ${localState}`}><span /><div><strong>{statusTitle || defaultStatusTitle}</strong><small>{statusDetail || defaultStatusDetail}</small></div></div>
    <small className="ccs-sidebar-footnote">Local · gratuit · contrôlé</small>
  </aside>;
}
