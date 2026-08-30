"use client";

import { useEffect, useMemo, useState } from "react";

export type DolaView = "cockpit" | "matrix" | "validation";
export type PlatformId = "dola" | "vibes" | "qwen";
type AccountState = "Actif" | "À vérifier" | "À connecter" | "Hors ligne";
type CellStatus = "Prêt" | "En cours" | "Téléchargé" | "À vérifier" | "Manquant" | "Libre";
type MatrixFilter = "all" | "missing" | "review";
type ValidationDecision = "Garder" | "Rejeter" | "À refaire" | "Scène validée" | null;
const CELL_STATUSES: readonly CellStatus[] = ["Prêt", "En cours", "Téléchargé", "À vérifier", "Manquant", "Libre"];

type PlatformDefinition = {
  id: PlatformId;
  name: string;
  shortName: string;
  url: string;
  description: string;
  accent: "green" | "cyan" | "orange";
};

export const PLATFORMS: readonly PlatformDefinition[] = [
  { id: "dola", name: "Dola", shortName: "DOLA", url: "https://www.dola.com/chat/", description: "Assistant conversationnel", accent: "green" },
  { id: "vibes", name: "Vibes", shortName: "VIBES", url: "https://vibes.ai/", description: "Espace IA externe", accent: "cyan" },
  { id: "qwen", name: "Qwen Studio", shortName: "QWEN", url: "https://chat.qwen.ai/", description: "Studio conversationnel", accent: "orange" },
];

const DEFAULT_PLATFORM_ID: PlatformId = "dola";

type DolaAccount = {
  id: number;
  state: AccountState;
  detail: string;
  scene: string;
  lastActivity: string;
  accent: "green" | "cyan" | "orange" | "gray";
};

type DolaScene = {
  id: number;
  title: string;
  setting: string;
  image: string;
  sourceName: string;
  prompt: string;
  variant: string;
  duration: string;
};

type MatrixCell = {
  key: string;
  sceneId: number;
  accountId: number;
  status: CellStatus;
  variant: string;
  fileName: string;
  resolution: string;
  updatedAt: string;
};

type TimelineEvent = {
  id: string;
  date: string;
  time: string;
  scene: string;
  accountId: number;
  action: string;
  status: CellStatus;
};

const ACCOUNTS: DolaAccount[] = [
  { id: 1, state: "Actif", detail: "Prêt", scene: "Scène 01 · Extérieur", lastActivity: "Il y a 2 min", accent: "green" },
  { id: 2, state: "À vérifier", detail: "Génération en cours", scene: "Scène 02 · Ouverture", lastActivity: "Il y a 1 min", accent: "orange" },
  { id: 3, state: "À connecter", detail: "En attente de tâche", scene: "Scène 03 · Cuisine", lastActivity: "Il y a 15 min", accent: "cyan" },
  { id: 4, state: "Hors ligne", detail: "Hors ligne", scene: "Aucune scène assignée", lastActivity: "Il y a 1 h 12 min", accent: "gray" },
];

const SCENES: DolaScene[] = [
  {
    id: 1,
    title: "Approche extérieure",
    setting: "Ext. cabane · Aube",
    image: "/dola/scene-01.png",
    sourceName: "source_scene01.png",
    prompt: "Visite subjective d'une petite cabane dans les arbres à l'aube, caméra lente en approche, brume légère entre les branches, lumière dorée naturelle, mouvement fluide et réaliste.",
    variant: "Variante 1",
    duration: "00:08",
  },
  {
    id: 2,
    title: "Porte qui s’ouvre",
    setting: "Int. entrée · Matin",
    image: "/dola/scene-02.png",
    sourceName: "source_scene02.png",
    prompt: "La caméra franchit doucement une porte en bois qui s'ouvre vers une cabane chaleureuse, lumière naturelle venant de la droite, profondeur de champ douce, mouvement POV stable, sans texte.",
    variant: "Variante 2",
    duration: "00:07",
  },
  {
    id: 3,
    title: "Cuisine compacte",
    setting: "Int. cuisine · Jour",
    image: "/dola/scene-03.png",
    sourceName: "source_scene03.png",
    prompt: "Travelling vertical dans une petite cuisine de cabane, bois clair, objets simples et crédibles, caméra à hauteur des yeux, mouvement lent vers le plan de travail, ambiance documentaire.",
    variant: "Variante 1",
    duration: "00:09",
  },
  {
    id: 4,
    title: "Escalier intérieur",
    setting: "Int. escalier · Fin d’après-midi",
    image: "/dola/scene-04.png",
    sourceName: "source_scene04.png",
    prompt: "La caméra monte un escalier étroit en bois dans une cabane, rayon de soleil visible, légers mouvements naturels de marche, rendu réaliste, aucune personne, aucun logo.",
    variant: "Variante 3",
    duration: "00:08",
  },
  {
    id: 5,
    title: "Coin nuit",
    setting: "Int. mezzanine · Crépuscule",
    image: "/dola/scene-05.png",
    sourceName: "source_scene05.png",
    prompt: "Découverte d'un coin nuit douillet dans une cabane, caméra qui pivote légèrement depuis l'escalier, lumière chaude du crépuscule, literie texturée, mouvement cinématographique maîtrisé.",
    variant: "Variante 1",
    duration: "00:12",
  },
  {
    id: 6,
    title: "Balcon final",
    setting: "Ext. balcon · Golden hour",
    image: "/dola/scene-06.png",
    sourceName: "source_scene06.png",
    prompt: "Sortie vers le balcon d'une cabane perchée, ouverture sur la forêt et la vallée, caméra qui avance doucement vers la rambarde, golden hour, respiration visuelle, sans texte.",
    variant: "Variante 2",
    duration: "00:10",
  },
];

const STATUS_GRID: CellStatus[][] = [
  ["Prêt", "En cours", "Téléchargé", "À vérifier"],
  ["Téléchargé", "À vérifier", "Libre", "Manquant"],
  ["Manquant", "Prêt", "À vérifier", "Libre"],
  ["Libre", "Manquant", "Téléchargé", "En cours"],
  ["Prêt", "Téléchargé", "Libre", "À vérifier"],
  ["Manquant", "Libre", "Prêt", "Libre"],
];

const INITIAL_CELLS: MatrixCell[] = SCENES.flatMap((scene, sceneIndex) => ACCOUNTS.map((account, accountIndex) => ({
  key: `${scene.id}-${account.id}`,
  sceneId: scene.id,
  accountId: account.id,
  status: STATUS_GRID[sceneIndex][accountIndex],
  variant: accountIndex === 1 && sceneIndex < 3 ? "Variante 2" : scene.variant,
  fileName: `dola_${String(scene.id).padStart(2, "0")}_v${accountIndex + 1}.mp4`,
  resolution: "1080 × 1920 · 9:16",
  updatedAt: sceneIndex === 0 ? "24/05/2025 · 14:32" : "24/05/2025 · 13:58",
})));

const INITIAL_EVENTS: TimelineEvent[] = [
  { id: "evt-01", date: "24/05/2025", time: "14:32:18", scene: "Scène 01", accountId: 1, action: "Téléchargement manuel", status: "Téléchargé" },
  { id: "evt-02", date: "24/05/2025", time: "14:30:52", scene: "Scène 02", accountId: 2, action: "Génération démarrée manuellement", status: "En cours" },
  { id: "evt-03", date: "24/05/2025", time: "14:28:07", scene: "Scène 01", accountId: 1, action: "Prompt copié", status: "Prêt" },
  { id: "evt-04", date: "24/05/2025", time: "14:25:41", scene: "Scène 03", accountId: 3, action: "Mise en attente", status: "À vérifier" },
  { id: "evt-05", date: "24/05/2025", time: "14:23:10", scene: "Scène 04", accountId: 1, action: "Clip manquant signalé", status: "Manquant" },
  { id: "evt-06", date: "24/05/2025", time: "14:20:03", scene: "Scène 01", accountId: 1, action: "Génération démarrée manuellement", status: "Prêt" },
];

const STORAGE_KEY_PREFIX = "ai-operations-deck-state-v3";

function storageKeyForPlatform(platformId: PlatformId): string {
  return `${STORAGE_KEY_PREFIX}-${platformId}`;
}

export default function DolaOperationsDeck({ view }: { view: DolaView }) {
  const [cells, setCells] = useState<MatrixCell[]>(INITIAL_CELLS);
  const [events, setEvents] = useState<TimelineEvent[]>(INITIAL_EVENTS);
  const [platformId, setPlatformId] = useState<PlatformId>(DEFAULT_PLATFORM_ID);
  const [selectedAccountId, setSelectedAccountId] = useState(1);
  const [selectedSceneId, setSelectedSceneId] = useState(2);
  const [selectedCellKey, setSelectedCellKey] = useState("2-2");
  const [validationSceneId, setValidationSceneId] = useState(5);
  const [validationVariant, setValidationVariant] = useState(SCENES[4].variant);
  const [matrixFilter, setMatrixFilter] = useState<MatrixFilter>("all");
  const [validationDecision, setValidationDecision] = useState<ValidationDecision>(null);
  const [packPrepared, setPackPrepared] = useState(false);
  const [showDiffOnly, setShowDiffOnly] = useState(true);
  const [isPlaying, setIsPlaying] = useState(false);
  const [previewProgress, setPreviewProgress] = useState(0.59);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [hydrated, setHydrated] = useState(false);

  useEffect(() => {
    const hydrate = () => {
      try {
        const saved = window.localStorage.getItem(storageKeyForPlatform(platformId));
        if (saved) {
          const parsed = JSON.parse(saved) as {
            cells?: MatrixCell[];
            events?: TimelineEvent[];
            selectedAccountId?: number;
            selectedSceneId?: number;
            selectedCellKey?: string;
            validationSceneId?: number;
            validationVariant?: string;
            packPrepared?: boolean;
          };
          if (isPersistedCells(parsed.cells)) setCells(parsed.cells);
          if (isPersistedEvents(parsed.events)) setEvents(parsed.events.slice(0, 12));
          if (isValidId(parsed.selectedAccountId, ACCOUNTS.length)) setSelectedAccountId(parsed.selectedAccountId);
          if (isValidId(parsed.selectedSceneId, SCENES.length)) setSelectedSceneId(parsed.selectedSceneId);
          if (isValidCellKey(parsed.selectedCellKey)) setSelectedCellKey(parsed.selectedCellKey);
          if (isValidId(parsed.validationSceneId, SCENES.length)) setValidationSceneId(parsed.validationSceneId);
          if (typeof parsed.validationVariant === "string" && parsed.validationVariant.trim()) setValidationVariant(parsed.validationVariant);
          if (typeof parsed.packPrepared === "boolean") setPackPrepared(parsed.packPrepared);
        }
      } catch {
        // L’état de démonstration reste utilisable si le stockage du navigateur est indisponible.
      }
      setHydrated(true);
    };
    const timer = window.setTimeout(hydrate, 0);
    return () => window.clearTimeout(timer);
  }, [platformId]);

  useEffect(() => {
    if (!hydrated) return;
    try {
      window.localStorage.setItem(storageKeyForPlatform(platformId), JSON.stringify({ cells, events, selectedAccountId, selectedSceneId, selectedCellKey, validationSceneId, validationVariant, packPrepared }));
    } catch {
      // L’interface reste fonctionnelle même si le navigateur bloque localStorage.
    }
  }, [cells, events, hydrated, packPrepared, platformId, selectedAccountId, selectedCellKey, selectedSceneId, validationSceneId, validationVariant]);

  useEffect(() => {
    if (!isPlaying) return undefined;
    const timer = window.setInterval(() => {
      setPreviewProgress((current) => {
        if (current >= 0.995) {
          setIsPlaying(false);
          return 0;
        }
        return Math.min(1, current + 0.012);
      });
    }, 120);
    return () => window.clearInterval(timer);
  }, [isPlaying]);

  const platform = PLATFORMS.find((item) => item.id === platformId) ?? PLATFORMS[0];
  const selectedCell = cells.find((cell) => cell.key === selectedCellKey) ?? cells[0];
  const selectedScene = SCENES.find((scene) => scene.id === selectedCell.sceneId) ?? SCENES[0];
  const validationScene = SCENES.find((scene) => scene.id === validationSceneId) ?? SCENES[4];
  const validationCellA = cells.find((cell) => cell.key === `${validationScene.id}-1`) ?? cells[0];
  const validationCellB = cells.find((cell) => cell.key === `${validationScene.id}-2`) ?? cells[1];
  const priorityCell = cells.find((cell) => cell.status === "Manquant") ?? cells.find((cell) => cell.status === "En cours") ?? cells[0];
  const priorityScene = SCENES.find((scene) => scene.id === priorityCell.sceneId) ?? SCENES[0];
  const counts = useMemo(() => ({
    activeAccounts: ACCOUNTS.filter((account) => account.state === "Actif" || account.state === "À vérifier").length,
    inProgress: cells.filter((cell) => cell.status === "En cours").length,
    downloaded: cells.filter((cell) => cell.status === "Téléchargé").length,
    missing: cells.filter((cell) => cell.status === "Manquant").length,
    reviewed: cells.filter((cell) => cell.status === "À vérifier").length,
  }), [cells]);

  const selectCell = (cell: MatrixCell) => {
    setSelectedCellKey(cell.key);
    setSelectedSceneId(cell.sceneId);
    setSelectedAccountId(cell.accountId);
  };

  const selectAccount = (accountId: number) => {
    setSelectedAccountId(accountId);
    const matchingCell = cells.find((cell) => cell.sceneId === selectedSceneId && cell.accountId === accountId);
    if (matchingCell) setSelectedCellKey(matchingCell.key);
  };

  const selectScene = (sceneId: number) => {
    setSelectedSceneId(sceneId);
    const matchingCell = cells.find((cell) => cell.sceneId === sceneId && cell.accountId === selectedAccountId) ?? cells.find((cell) => cell.sceneId === sceneId);
    if (matchingCell) setSelectedCellKey(matchingCell.key);
  };

  const selectValidationScene = (sceneId: number) => {
    setValidationSceneId(sceneId);
    setValidationDecision(null);
    setIsPlaying(false);
    setPreviewProgress(0.59);
    const matchingCell = cells.find((cell) => cell.sceneId === sceneId && cell.accountId === 1);
    if (matchingCell) setValidationVariant(matchingCell.variant);
  };

  const selectPlatform = (nextPlatformId: PlatformId) => {
    if (nextPlatformId === platformId) return;
    const nextPlatform = PLATFORMS.find((item) => item.id === nextPlatformId) ?? PLATFORMS[0];
    setHydrated(false);
    setPlatformId(nextPlatformId);
    setCells(INITIAL_CELLS);
    setEvents(INITIAL_EVENTS);
    setSelectedAccountId(1);
    setSelectedSceneId(2);
    setSelectedCellKey("2-2");
    setValidationSceneId(5);
    setValidationVariant(SCENES[4].variant);
    setValidationDecision(null);
    setPackPrepared(false);
    setNotice(`Plateforme active : ${nextPlatform.name}. Son historique local est isolé.`);
  };

  const appendEvent = (sceneId: number, accountId: number, action: string, status: CellStatus) => {
    const now = new Date();
    const date = new Intl.DateTimeFormat("fr-FR", { day: "2-digit", month: "2-digit", year: "numeric" }).format(now);
    const time = new Intl.DateTimeFormat("fr-FR", { hour: "2-digit", minute: "2-digit", second: "2-digit" }).format(now);
    setEvents((current) => [{ id: `evt-${Date.now()}`, date, time, scene: `Scène ${String(sceneId).padStart(2, "0")}`, accountId, action, status }, ...current].slice(0, 12));
  };

  const changeCellStatus = (cellKey: string, status: CellStatus, action = "Statut local modifié") => {
    const cell = cells.find((item) => item.key === cellKey);
    const scene = cell ? SCENES.find((item) => item.id === cell.sceneId) : undefined;
    if (!cell || !scene || cell.status === status) return;
    setCells((current) => current.map((item) => item.key === cellKey ? { ...item, status, updatedAt: "Aujourd’hui · maintenant" } : item));
    appendEvent(cell.sceneId, cell.accountId, action, status);
    setNotice(`${scene.title} · ${status}. Aucun clic ${platform.name} n’a été automatisé.`);
  };

  const copyPrompt = async (prompt: string, key: string) => {
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(prompt);
      } else {
        const helper = document.createElement("textarea");
        helper.value = prompt;
        helper.setAttribute("readonly", "true");
        helper.style.position = "fixed";
        helper.style.opacity = "0";
        document.body.appendChild(helper);
        helper.select();
        if (!document.execCommand("copy")) throw new Error("Presse-papiers indisponible");
        helper.remove();
      }
      setCopiedKey(key);
      setNotice(`Prompt copié dans le presse-papiers. Colle-le manuellement dans ${platform.name}.`);
      window.setTimeout(() => setCopiedKey((current) => current === key ? null : current), 2200);
    } catch {
      setNotice("Copie impossible dans ce navigateur. Sélectionne le prompt pour le copier manuellement.");
    }
  };

  const handleValidationDecision = (decision: Exclude<ValidationDecision, null>) => {
    setValidationDecision(decision);
    const nextStatus: CellStatus = decision === "À refaire" ? "À vérifier" : decision === "Rejeter" ? "Manquant" : decision === "Scène validée" ? "Téléchargé" : "Prêt";
    changeCellStatus(validationCellA.key, nextStatus, decision === "Scène validée" ? "Scène validée localement" : `Clip ${decision.toLowerCase()}`);
  };

  const prepareCapCutPack = () => {
    if (packPrepared) {
      setNotice("Le pack CapCut est déjà préparé localement. Aucun doublon n’a été créé.");
      return;
    }
    setPackPrepared(true);
    setNotice(`Pack CapCut préparé localement : les médias ${platform.name} sont classés pour le montage final, sans montage automatique.`);
    appendEvent(validationScene.id, validationCellA.accountId, "Pack médias CapCut préparé", "Prêt");
  };

  return <main className="dola-page">
    <header className="dola-header">
      <a className="dola-brand" href="/v2" aria-label="Retour au Studio V2"><span className="dola-brand-mark" aria-hidden="true">A</span><span><strong>AI OPERATIONS DECK</strong><small>COORDONNER DES SESSIONS IA MANUELLEMENT</small></span></a>
      <div className="dola-header-note"><span className="dola-icon-circle" aria-hidden="true">◎</span><div className="dola-platform-summary"><small>PLATEFORME ACTIVE</small><strong>{platform.name}</strong><span>{platform.description}</span></div><div className="dola-platform-picker" role="tablist" aria-label="Choisir la plateforme IA"><span className="dola-platform-picker-label">FOURNISSEUR</span>{PLATFORMS.map((item) => <button key={item.id} type="button" role="tab" aria-selected={platform.id === item.id} className={platform.id === item.id ? `active ${item.accent}` : ""} onClick={() => selectPlatform(item.id)}>{item.shortName}</button>)}</div><a className="dola-platform-open" href={platform.url} target="_blank" rel="noreferrer">Ouvrir {platform.name} ↗</a></div>
      <div className="dola-system-state"><small>DECK LOCAL OPÉRATIONNEL</small><strong><span className={`dola-state-dot ${platform.accent}`} /> Données synchronisées localement</strong></div>
    </header>

    <nav className="dola-view-nav" aria-label="Vues AI Operations Deck">
      <a className={view === "cockpit" ? "active" : ""} href="/v2/dola" aria-current={view === "cockpit" ? "page" : undefined}>Cockpit principal</a>
      <a className={view === "matrix" ? "active" : ""} href="/v2/dola/matrice" aria-current={view === "matrix" ? "page" : undefined}>Matrice de production</a>
      <a className={view === "validation" ? "active" : ""} href="/v2/dola/validation" aria-current={view === "validation" ? "page" : undefined}>Laboratoire de validation</a>
      <span className="dola-view-nav-spacer" />
      <a className="dola-v2-button" href="/v2">← Studio V2</a>
      <span className="dola-manual-badge"><span className="dola-state-dot orange" /> Actions {platform.name} manuelles</span>
    </nav>

    {view === "cockpit" ? <CockpitView platform={platform} accounts={ACCOUNTS} scenes={SCENES} cells={cells} events={events} counts={counts} selectedAccountId={selectedAccountId} selectedSceneId={selectedSceneId} priorityCell={priorityCell} priorityScene={priorityScene} copiedKey={copiedKey} onSelectAccount={selectAccount} onSelectScene={selectScene} onSelectCell={selectCell} onCopyPrompt={copyPrompt} onChangeStatus={changeCellStatus} onExport={prepareCapCutPack} /> : null}
    {view === "matrix" ? <MatrixView platform={platform} accounts={ACCOUNTS} scenes={SCENES} cells={cells} events={events} counts={counts} selectedCell={selectedCell} selectedScene={selectedScene} copiedKey={copiedKey} filter={matrixFilter} onFilterChange={setMatrixFilter} onSelectCell={selectCell} onCopyPrompt={copyPrompt} onChangeStatus={changeCellStatus} /> : null}
    {view === "validation" ? <ValidationView platform={platform} accounts={ACCOUNTS} scenes={SCENES} cells={cells} events={events} counts={counts} validationScene={validationScene} validationCellA={validationCellA} validationCellB={validationCellB} validationVariant={validationVariant} decision={validationDecision} packPrepared={packPrepared} showDiffOnly={showDiffOnly} isPlaying={isPlaying} previewProgress={previewProgress} copiedKey={copiedKey} onSelectScene={selectValidationScene} onDecision={handleValidationDecision} onPreparePack={prepareCapCutPack} onCopyPrompt={copyPrompt} onChangeStatus={changeCellStatus} onVariantChange={setValidationVariant} onToggleDiff={() => setShowDiffOnly((current) => !current)} onTogglePlay={() => setIsPlaying((current) => !current)} onSeek={(value) => setPreviewProgress(value)} /> : null}

    {notice ? <div className="dola-notice" role="status"><span className="dola-notice-mark" aria-hidden="true">✓</span><span>{notice}</span><button type="button" aria-label="Fermer la notification" onClick={() => setNotice(null)}>×</button></div> : null}
    <footer className="dola-footer"><span>Interface locale · données fictives de démonstration</span><span>CapCut = montage final uniquement · {platform.name} = actions manuelles</span><span>v0.2 · état conservé sur cet appareil</span></footer>
  </main>;
}

type SharedViewProps = {
  platform: PlatformDefinition;
  accounts: DolaAccount[];
  scenes: DolaScene[];
  cells: MatrixCell[];
  events: TimelineEvent[];
  counts: { activeAccounts: number; inProgress: number; downloaded: number; missing: number; reviewed: number };
  copiedKey: string | null;
  onCopyPrompt: (prompt: string, key: string) => void;
  onChangeStatus: (cellKey: string, status: CellStatus, action?: string) => void;
};

function CockpitView({ platform, accounts, scenes, cells, events, counts, selectedAccountId, selectedSceneId, priorityCell, priorityScene, copiedKey, onSelectAccount, onSelectScene, onSelectCell, onCopyPrompt, onChangeStatus, onExport }: SharedViewProps & {
  selectedAccountId: number;
  selectedSceneId: number;
  priorityCell: MatrixCell;
  priorityScene: DolaScene;
  onSelectAccount: (id: number) => void;
  onSelectScene: (id: number) => void;
  onSelectCell: (cell: MatrixCell) => void;
  onExport: () => void;
}) {
  return <section className="dola-cockpit-layout">
    <aside className="dola-panel dola-accounts-panel">
      <PanelHeading icon="◎" title="Atlas des sessions" detail="Comptes manuels authentifiés" />
      <div className="dola-account-list">
        {accounts.map((account) => <button key={account.id} type="button" className={`dola-account-card ${selectedAccountId === account.id ? "selected" : ""} accent-${account.accent}`} onClick={() => onSelectAccount(account.id)}>
          <span className="dola-account-top"><strong>{accountLabel(account, platform)}</strong><span className={`dola-status-chip ${statusClass(account.state)}`}>{account.state}<i className={`dola-state-dot ${account.accent}`} /></span></span>
          <span className="dola-account-field"><small>Statut</small><em>{account.detail}</em></span>
          <span className="dola-account-field"><small>Scène assignée</small><b>{account.scene}</b></span>
          <span className="dola-account-field"><small>Dernière activité</small><b>{account.lastActivity}</b></span>
        </button>)}
      </div>
      <div className="dola-capacity-card"><span className="dola-kicker">CAPACITÉ GLOBALE</span><div className="dola-capacity-grid"><CapacityValue value={`${counts.activeAccounts}/4`} label="comptes actifs" accent="cyan" /><CapacityValue value={String(counts.inProgress)} label="tâches en cours" accent="orange" /><CapacityValue value={String(counts.downloaded)} label="clips téléchargés" accent="green" /><CapacityValue value={String(counts.missing)} label="clips manquants" accent="red" /></div></div>
    </aside>

    <section className="dola-panel dola-queue-panel">
      <PanelHeading icon="☷" title="File de production" detail={`${scenes.length} scènes · ${counts.inProgress} en cours · ${counts.downloaded} téléchargées`} />
      <div className="dola-queue-list">
        {scenes.slice(0, 4).map((scene) => {
          const cell = cells.find((item) => item.sceneId === scene.id && item.accountId === selectedAccountId) ?? cells.find((item) => item.sceneId === scene.id) ?? cells[0];
          const account = accounts.find((item) => item.id === cell.accountId) ?? accounts[0];
          return <button key={scene.id} type="button" className={`dola-queue-row ${selectedSceneId === scene.id ? "selected" : ""}`} onClick={() => { onSelectScene(scene.id); onSelectCell(cell); }}>
            <span className="dola-queue-image"><img src={scene.image} alt={`Source ${scene.title}`} loading="lazy" decoding="async" /><b>{String(scene.id).padStart(2, "0")}</b></span>
            <span className="dola-queue-main"><strong>{`Scène ${String(scene.id).padStart(2, "0")} · ${scene.title}`}</strong><em>Prompt (aperçu)</em><small>{scene.prompt}</small><span className="dola-queue-link">Voir les preuves →</span></span>
            <span className="dola-queue-meta"><small>COMPTE</small><strong className={`text-${account.accent}`}>{accountLabel(account, platform)}</strong><small>VARIANTE</small><b>{cell.variant}</b></span>
            <span className="dola-queue-meta"><small>STATUT</small><strong className={`dola-status-text ${statusClass(cell.status)}`}>{cell.status}</strong><span>{cell.fileName}</span></span>
            <span className="dola-queue-validation"><small>VALIDATION</small><i className={cell.status === "Téléchargé" ? "valid" : "pending"}>{cell.status === "Téléchargé" ? "✓" : "○"}</i><b>{cell.status === "Téléchargé" ? "VALIDÉ" : "EN ATTENTE"}</b></span>
          </button>;
        })}
      </div>
      <div className="dola-queue-foot"><span>Affichage prioritaire des quatre prochaines scènes</span><a href="/v2/dola/matrice">Ouvrir la matrice complète →</a></div>
    </section>

    <aside className="dola-panel dola-action-panel">
      <PanelHeading icon="⊙" title="Prochaine action" detail="Une action à la fois" />
      <div className="dola-priority-card"><span className="dola-priority-label"><i>!</i> ACTION REQUISE</span><strong>{`Scène ${String(priorityScene.id).padStart(2, "0")} · ${priorityScene.title}`}</strong><small>Étape 1 sur 4</small><h3>Copiez le prompt</h3><p>Copiez le prompt ci-dessous puis collez-le dans {platform.name}.</p><button type="button" className="dola-button dola-button-cyan" onClick={() => onCopyPrompt(priorityScene.prompt, `priority-${priorityScene.id}`)}>{copiedKey === `priority-${priorityScene.id}` ? "✓ Prompt copié" : "▣ Copier le prompt"}</button>{priorityCell.status === "En cours" ? <button type="button" className="dola-button dola-button-ghost" onClick={() => onChangeStatus(priorityCell.key, "Téléchargé", "Téléchargement manuel confirmé")}>Marquer le clip téléchargé</button> : null}</div>
      <ol className="dola-manual-steps"><ManualStep number="1" title="Copier le prompt" detail="Préparer le texte depuis ce deck." active /><ManualStep number="2" title={`Coller dans ${platform.name}`} detail="Colle le prompt et vérifie les paramètres." /><ManualStep number="3" title="Générer manuellement" detail={`Lance la génération dans ${platform.name}.`} /><ManualStep number="4" title="Télécharger le clip" detail="Récupère le média puis vérifie la scène." /></ol>
      <button type="button" className="dola-export-card" onClick={onExport}><span className="dola-export-icon">⇥</span><span><strong>Exporter les médias<br />pour CapCut</strong><small>Classer et préparer uniquement — montage final dans CapCut</small></span><b>›</b></button>
    </aside>

    <TimelinePanel events={events} platform={platform} />
  </section>;
}

function MatrixView({ platform, accounts, scenes, cells, events, counts, selectedCell, selectedScene, copiedKey, filter, onFilterChange, onSelectCell, onCopyPrompt, onChangeStatus }: SharedViewProps & {
  selectedCell: MatrixCell;
  selectedScene: DolaScene;
  filter: MatrixFilter;
  onFilterChange: (filter: MatrixFilter) => void;
  onSelectCell: (cell: MatrixCell) => void;
}) {
  const visibleScenes = scenes.filter((scene) => filter === "all" || cells.some((cell) => cell.sceneId === scene.id && (filter === "missing" ? cell.status === "Manquant" : cell.status === "À vérifier")));
  const selectedAccount = accounts.find((account) => account.id === selectedCell.accountId) ?? accounts[0];
  return <section className="dola-matrix-page">
    <div className="dola-page-heading"><div><span className="dola-kicker">ESPACE LOCAL · COORDINATION {platform.shortName}</span><h2>Matrice de production</h2><p>Distribuer les scènes, suivre les variantes et laisser chaque action {platform.name} manuelle.</p></div><div className="dola-one-action"><span>→</span><strong>Une seule prochaine action</strong><small>La cellule sélectionnée reste la preuve de travail.</small></div></div>
    <div className="dola-matrix-toolbar"><div className="dola-filter-group" role="group" aria-label="Filtrer la matrice"><FilterButton active={filter === "all"} onClick={() => onFilterChange("all")} label="Toutes les scènes" /><FilterButton active={filter === "missing"} onClick={() => onFilterChange("missing")} label="Manquantes" count={counts.missing} tone="red" /><FilterButton active={filter === "review"} onClick={() => onFilterChange("review")} label="À vérifier" count={counts.reviewed} tone="orange" /></div><span className="dola-manual-callout"><span className="dola-state-dot orange" /> Actions {platform.name} manuelles</span></div>
    <div className="dola-matrix-workspace">
      <div className="dola-matrix-scroll"><div className="dola-matrix-grid" role="table" aria-label={`Matrice de production par scène et sessions ${platform.name}`}>
        <div className="dola-matrix-corner" role="columnheader">SCÈNES</div>{accounts.map((account) => <div key={account.id} className="dola-matrix-account-head" role="columnheader">{accountLabel(account, platform)}</div>)}
        {visibleScenes.map((scene) => <div className="dola-matrix-row" role="row" key={scene.id}><div className="dola-matrix-scene" role="rowheader"><span>›</span><img src={scene.image} alt="" loading="lazy" decoding="async" /><strong>{`SCÈNE ${String(scene.id).padStart(2, "0")}`}</strong><small>{scene.setting}</small></div>{accounts.map((account) => { const cell = cells.find((item) => item.key === `${scene.id}-${account.id}`) ?? cells[0]; return <button key={cell.key} type="button" className={`dola-matrix-cell ${statusClass(cell.status)} ${selectedCell.key === cell.key ? "selected" : ""}`} onClick={() => onSelectCell(cell)}><StatusGlyph status={cell.status} /><span>{cell.status.toUpperCase()}</span></button>; })}</div>)}
      </div></div>
      <MatrixInspector platform={platform} cell={selectedCell} scene={selectedScene} account={selectedAccount} copiedKey={copiedKey} onCopyPrompt={onCopyPrompt} onChangeStatus={onChangeStatus} />
    </div>
    <div className="dola-manual-note"><span className="dola-icon-circle" aria-hidden="true">i</span><div><strong>Actions {platform.name} manuelles</strong><p>Cette matrice coordonne les scènes et les comptes. La génération {platform.name} est effectuée manuellement en dehors de cet outil.</p></div></div>
    <TimelinePanel events={events} platform={platform} compact />
  </section>;
}

function ValidationView({ platform, accounts, scenes, cells, events, counts, validationScene, validationCellA, validationCellB, validationVariant, decision, packPrepared, showDiffOnly, isPlaying, previewProgress, copiedKey, onSelectScene, onDecision, onPreparePack, onCopyPrompt, onVariantChange, onToggleDiff, onTogglePlay, onSeek }: SharedViewProps & {
  validationScene: DolaScene;
  validationCellA: MatrixCell;
  validationCellB: MatrixCell;
  validationVariant: string;
  decision: ValidationDecision;
  packPrepared: boolean;
  showDiffOnly: boolean;
  isPlaying: boolean;
  previewProgress: number;
  onSelectScene: (id: number) => void;
  onDecision: (decision: Exclude<ValidationDecision, null>) => void;
  onPreparePack: () => void;
  onVariantChange: (variant: string) => void;
  onToggleDiff: () => void;
  onTogglePlay: () => void;
  onSeek: (value: number) => void;
}) {
  const accountA = accounts.find((account) => account.id === validationCellA.accountId) ?? accounts[0];
  const accountB = accounts.find((account) => account.id === validationCellB.accountId) ?? accounts[1];
  return <section className="dola-validation-page">
    <aside className="dola-validation-filters dola-panel"><PanelHeading icon="≡" title="Filtres" detail="Filtrage local" /><label className="dola-field-label" htmlFor="dola-campaign">PROJET</label><select id="dola-campaign" className="dola-select" defaultValue="cabane"><option value="cabane">CABANE_2025 · Série verticale</option><option value="test">TEST_LOCAL · Démonstration</option></select><span className="dola-field-label">PLATEFORME</span><strong className="dola-platform-filter"><span className={`dola-state-dot ${platform.accent}`} />{platform.name}<small>Comparaison locale</small></strong><span className="dola-field-label">SCÈNES</span><div className="dola-validation-scene-list">{scenes.map((scene) => <button type="button" key={scene.id} className={validationScene.id === scene.id ? "selected" : ""} onClick={() => onSelectScene(scene.id)}><span>{String(scene.id).padStart(2, "0")} · {scene.title}</span><i className={scene.id === validationScene.id ? "review" : scene.id < 5 ? "valid" : "empty"}>{scene.id === validationScene.id ? "◌" : scene.id < 5 ? "✓" : "○"}</i></button>)}</div><span className="dola-field-label">COMPTES / SESSIONS</span><div className="dola-account-filter">{accounts.map((account) => <span key={account.id}><i className={`dola-state-dot ${account.accent}`} />{accountLabel(account, platform)}<b>{cells.filter((cell) => cell.accountId === account.id && cell.status !== "Libre").length}</b></span>)}</div><label className="dola-toggle-row"><input type="checkbox" checked={showDiffOnly} onChange={onToggleDiff} /><span>Afficher seulement les différences</span><i /></label><div className="dola-filter-foot"><span>{counts.downloaded} clips téléchargés</span><span>{counts.missing} clips manquants</span></div></aside>

    <section className="dola-compare-panel dola-panel"><div className="dola-compare-heading"><div><span className="dola-kicker">{platform.shortName} · SCÈNE {String(validationScene.id).padStart(2, "0")} · {validationScene.setting.toUpperCase()}</span><h2>{validationScene.title}</h2><span className={`dola-decision-badge ${decisionClass(decision)}`}>{decision ?? "À comparer"}</span></div><label className="dola-variant-select">VARIANTE<select value={validationVariant} onChange={(event) => onVariantChange(event.target.value)}><option>Variante 1</option><option>Variante 2</option><option>Variante 3</option></select></label></div><div className="dola-clip-pair"><ClipPreview platform={platform} label="A" account={accountA} scene={validationScene} variant={validationVariant} imageFilter="none" progress={previewProgress} playing={isPlaying} onTogglePlay={onTogglePlay} onSeek={onSeek} /><div className="dola-diff-marker"><span>DIFF</span><strong>{showDiffOnly ? "12" : "—"}</strong><small>IMAGES</small></div><ClipPreview platform={platform} label="B" account={accountB} scene={validationScene} variant={validationVariant} imageFilter="warm" progress={previewProgress} playing={isPlaying} onTogglePlay={onTogglePlay} onSeek={onSeek} /></div><div className="dola-compare-timeline"><div className="dola-timeline-ruler"><span>00:00</span><span>00:03</span><span>00:06</span><span>00:09</span><span>00:12</span></div><div className="dola-compare-track"><span className="dola-track-marks" />{showDiffOnly ? <i style={{ left: "54%", width: "16%" }} /> : null}<b style={{ left: `${previewProgress * 100}%` }} /></div><div className="dola-compare-legend"><span><i className="cyan" /> Identique</span><span><i className="orange" /> Différence mineure</span><span><i className="red" /> Différence majeure</span><span>{isPlaying ? "Lecture synchronisée" : "Lecture en pause"}</span></div></div></section>

    <ProofPanel platform={platform} scene={validationScene} account={accountA} cell={validationCellA} variantOverride={validationVariant} copiedKey={copiedKey} onCopyPrompt={onCopyPrompt} decision={decision} />

    <div className="dola-validation-actions"><div className="dola-action-intro"><span className="dola-balance-icon">⚖</span><strong>DÉCISION SUR<br />CETTE SCÈNE</strong></div><button type="button" className="dola-decision-button keep" onClick={() => onDecision("Garder")}><b>✓</b><strong>Garder</strong><small>Conserver cette version</small></button><button type="button" className="dola-decision-button reject" onClick={() => onDecision("Rejeter")}><b>×</b><strong>Rejeter</strong><small>Ne pas utiliser</small></button><button type="button" className="dola-decision-button redo" onClick={() => onDecision("À refaire")}><b>↻</b><strong>À refaire</strong><small>Relancer manuellement</small></button><button type="button" className="dola-decision-button validated" onClick={() => onDecision("Scène validée")}><b>♢</b><strong>Scène validée</strong><small>Marquer localement</small></button><div className="dola-project-count"><small>STATUT GLOBAL DU PROJET</small><strong>{Math.max(0, 6 - counts.missing - (decision === "À refaire" ? 1 : 0))}</strong><span>scènes prêtes / {counts.missing} manquante{counts.missing > 1 ? "s" : ""}</span></div><button type="button" className={`dola-pack-button ${packPrepared ? "prepared" : ""}`} onClick={onPreparePack}><b>{packPrepared ? "✓" : "⇥"}</b><span><strong>{packPrepared ? "Pack CapCut préparé" : "Préparer le pack CapCut"}</strong><small>Classer les médias uniquement · montage final dans CapCut</small></span></button></div>
    <div className="dola-validation-timeline"><TimelinePanel events={events} platform={platform} compact /></div>
  </section>;
}

function MatrixInspector({ platform, cell, scene, account, copiedKey, onCopyPrompt, onChangeStatus }: { platform: PlatformDefinition; cell: MatrixCell; scene: DolaScene; account: DolaAccount; copiedKey: string | null; onCopyPrompt: (prompt: string, key: string) => void; onChangeStatus: (cellKey: string, status: CellStatus, action?: string) => void }) {
  return <aside className="dola-matrix-inspector dola-panel"><div className="dola-inspector-heading"><div><span className="dola-kicker">SÉLECTION · SCÈNE {String(scene.id).padStart(2, "0")} · {accountLabel(account, platform)}</span><h3>Preuve de production</h3></div><span className={`dola-status-chip ${statusClass(cell.status)}`}>{cell.status}</span></div><div className="dola-inspector-preview"><img src={scene.image} alt={scene.sourceName} loading="lazy" decoding="async" /><div><span>IMAGE SOURCE</span><strong>{scene.sourceName}</strong><small>{cell.resolution}</small></div></div><div className="dola-inspector-block"><span>PROMPT</span><p>{scene.prompt}</p><button type="button" className="dola-button dola-button-ghost" onClick={() => onCopyPrompt(scene.prompt, `matrix-${cell.key}`)}>{copiedKey === `matrix-${cell.key}` ? "✓ Prompt copié" : "▣ Copier le prompt"}</button></div><div className="dola-inspector-facts"><Fact label="VARIANTE" value={cell.variant} /><Fact label="COMPTE UTILISÉ" value={accountLabel(account, platform)} accent={account.accent} /><Fact label="FICHIER LOCAL" value={cell.fileName} /><Fact label="RÉSOLUTION" value={cell.resolution} /></div><div className="dola-status-editor"><label htmlFor="dola-cell-status">STATUT LOCAL</label><select id="dola-cell-status" value={cell.status} onChange={(event) => onChangeStatus(cell.key, event.target.value as CellStatus)}><option>Prêt</option><option>En cours</option><option>Téléchargé</option><option>À vérifier</option><option>Manquant</option><option>Libre</option></select><small>Cette modification ne lance aucune action dans {platform.name}.</small></div></aside>;
}

function ProofPanel({ platform, scene, account, cell, variantOverride, copiedKey, onCopyPrompt, decision }: { platform: PlatformDefinition; scene: DolaScene; account: DolaAccount; cell: MatrixCell; variantOverride?: string; copiedKey: string | null; onCopyPrompt: (prompt: string, key: string) => void; decision: ValidationDecision }) {
  return <aside className="dola-proof-panel dola-panel"><PanelHeading icon="▤" title="Fiche de preuve" detail="Données locales" /><div className="dola-proof-section"><span>PROMPT UTILISÉ</span><p>{scene.prompt}</p><button type="button" className="dola-copy-mini" onClick={() => onCopyPrompt(scene.prompt, `proof-${cell.key}`)}>{copiedKey === `proof-${cell.key}` ? "✓" : "▣"}</button></div><div className="dola-proof-image"><img src={scene.image} alt="Miniature source" loading="lazy" decoding="async" /><span><strong>{scene.sourceName}</strong><small>1024 × 1365 · image originale locale</small></span></div><div className="dola-proof-facts"><ProofFact label="VARIANTE" value={variantOverride ?? cell.variant} /><ProofFact label="COMPTE" value={accountLabel(account, platform)} accent={account.accent} /><ProofFact label="CHEMIN DU FICHIER" value={`${platform.shortName}_Downloads/CABANE_2025/scene${String(scene.id).padStart(2, "0")}/${cell.fileName}`} /><ProofFact label="RÉSOLUTION" value={cell.resolution} /><ProofFact label="DURÉE" value={scene.duration} /><ProofFact label="STATUT" value={decision ?? (cell.status === "À vérifier" ? "Différence à examiner" : cell.status)} accent={decision === "À refaire" ? "orange" : decision === "Rejeter" ? "red" : "green"} /></div><p className="dola-proof-note">La fiche documente le choix local. Elle ne lit aucun cookie, jeton ou compte {platform.name}.</p></aside>;
}

function ClipPreview({ platform, label, account, scene, variant, imageFilter, progress, playing, onTogglePlay, onSeek }: { platform: PlatformDefinition; label: string; account: DolaAccount; scene: DolaScene; variant: string; imageFilter: "none" | "warm"; progress: number; playing: boolean; onTogglePlay: () => void; onSeek: (value: number) => void }) {
  return <article className="dola-clip-card"><header><span className={`dola-clip-label clip-${label.toLowerCase()}`}>{label}</span><strong>{accountLabel(account, platform)}</strong><time>{scene.duration}</time></header><div className={`dola-clip-stage ${imageFilter === "warm" ? "warm" : ""}`}><img src={scene.image} alt={`Aperçu du clip ${label} · ${scene.title}`} loading="lazy" decoding="async" /><span className="dola-clip-overlay">{platform.shortName} · CLIP {label} · {variant}</span><button type="button" className="dola-clip-play" onClick={onTogglePlay} aria-label={playing ? `Mettre le clip ${label} en pause` : `Lire le clip ${label}`}><span>{playing ? "Ⅱ" : "▶"}</span></button><i className="dola-clip-progress" style={{ width: `${progress * 100}%` }} /></div><div className="dola-clip-controls"><span>{formatClipTime(progress * 12.18)}</span><input type="range" aria-label={`Position du clip ${label}`} min="0" max="1" step="0.01" value={progress} onChange={(event) => onSeek(Number(event.target.value))} /><span>00:12.18</span><button type="button" onClick={onTogglePlay}>{playing ? "Pause" : "Lecture"}</button></div></article>;
}

function TimelinePanel({ events, platform, compact = false }: { events: TimelineEvent[]; platform: PlatformDefinition; compact?: boolean }) {
  return <section className={`dola-panel dola-timeline-panel ${compact ? "compact" : ""}`}><div className="dola-timeline-heading"><PanelHeading icon="◔" title="Chronologie de production" detail={`Historique local · ${platform.shortName}`} /><span className="dola-timeline-count">{events.length} entrées</span></div><div className="dola-event-table-wrap"><table className="dola-event-table"><thead><tr><th>HORODATAGE</th><th>SCÈNE</th><th>COMPTE / SESSION</th><th>ACTION</th><th>RÉSULTAT</th></tr></thead><tbody>{events.slice(0, compact ? 5 : 6).map((event) => <tr key={event.id}><td>{event.date} <span>{event.time}</span></td><td>{event.scene}</td><td className={`text-${accountEventAccent(event.accountId)}`}>{accountLabel({ id: event.accountId }, platform)}</td><td>{event.action}</td><td><span className={`dola-table-status ${statusClass(event.status)}`}><StatusGlyph status={event.status} />{event.status}</span></td></tr>)}</tbody></table></div></section>;
}

function PanelHeading({ icon, title, detail }: { icon: string; title: string; detail: string }) {
  return <div className="dola-panel-heading"><span className="dola-panel-icon" aria-hidden="true">{icon}</span><div><h2>{title}</h2><small>{detail}</small></div></div>;
}

function CapacityValue({ value, label, accent }: { value: string; label: string; accent: string }) {
  return <div className={`dola-capacity-value text-${accent}`}><strong>{value}</strong><small>{label}</small></div>;
}

function ManualStep({ number, title, detail, active = false }: { number: string; title: string; detail: string; active?: boolean }) {
  return <li className={active ? "active" : ""}><span>{number}</span><div><strong>{title}</strong><small>{detail}</small></div></li>;
}

function FilterButton({ active, onClick, label, count, tone }: { active: boolean; onClick: () => void; label: string; count?: number; tone?: string }) {
  return <button type="button" className={`${active ? "active" : ""} ${tone ? `tone-${tone}` : ""}`} onClick={onClick}>{label}{typeof count === "number" ? <b>{count}</b> : null}</button>;
}

function Fact({ label, value, accent }: { label: string; value: string; accent?: string }) {
  return <div><span>{label}</span><strong className={accent ? `text-${accent}` : ""}>{value}</strong></div>;
}

function ProofFact({ label, value, accent }: { label: string; value: string; accent?: string }) {
  return <div><span>{label}</span><strong className={accent ? `text-${accent}` : ""}>{value}</strong></div>;
}

function StatusGlyph({ status }: { status: CellStatus }) {
  return <i className="dola-status-glyph" aria-hidden="true">{status === "Prêt" || status === "Téléchargé" ? "✓" : status === "Manquant" ? "−" : status === "En cours" ? "◌" : status === "À vérifier" ? "!" : "•"}</i>;
}

function statusClass(status: string): string {
  if (status === "Prêt" || status === "Téléchargé" || status === "Actif") return "green";
  if (status === "En cours" || status === "À connecter") return "cyan";
  if (status === "À vérifier") return "orange";
  if (status === "Manquant") return "red";
  return "gray";
}

function accountLabel(account: Pick<DolaAccount, "id">, platform: PlatformDefinition): string {
  return `${platform.shortName} ${String(account.id).padStart(2, "0")}`;
}

function accountEventAccent(accountId: number): string {
  if (accountId === 1) return "green";
  if (accountId === 2) return "orange";
  return "cyan";
}

function decisionClass(decision: ValidationDecision): string {
  if (decision === "Garder" || decision === "Scène validée") return "green";
  if (decision === "À refaire") return "orange";
  if (decision === "Rejeter") return "red";
  return "gray";
}

function isValidId(value: unknown, max: number): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 1 && value <= max;
}

function isValidCellKey(value: unknown): value is string {
  return typeof value === "string" && /^([1-6])-([1-4])$/.test(value);
}

function isCellStatus(value: unknown): value is CellStatus {
  return typeof value === "string" && CELL_STATUSES.includes(value as CellStatus);
}

function isPersistedCells(value: unknown): value is MatrixCell[] {
  if (!Array.isArray(value) || value.length !== INITIAL_CELLS.length) return false;
  const keys = new Set<string>();
  return value.every((entry) => {
    if (typeof entry !== "object" || entry === null) return false;
    const cell = entry as Partial<MatrixCell>;
    const valid = isValidId(cell.sceneId, SCENES.length) && isValidId(cell.accountId, ACCOUNTS.length) && isCellStatus(cell.status) && isValidCellKey(cell.key) && cell.key === `${cell.sceneId}-${cell.accountId}` && typeof cell.variant === "string" && typeof cell.fileName === "string" && typeof cell.resolution === "string" && typeof cell.updatedAt === "string";
    if (valid) keys.add(cell.key as string);
    return valid;
  }) && keys.size === INITIAL_CELLS.length;
}

function isPersistedEvents(value: unknown): value is TimelineEvent[] {
  return Array.isArray(value) && value.every((entry) => {
    if (typeof entry !== "object" || entry === null) return false;
    const event = entry as Partial<TimelineEvent>;
    return typeof event.id === "string" && typeof event.date === "string" && typeof event.time === "string" && typeof event.scene === "string" && isValidId(event.accountId, ACCOUNTS.length) && typeof event.action === "string" && isCellStatus(event.status);
  });
}

function formatClipTime(seconds: number): string {
  const safe = Math.max(0, seconds);
  return `00:${String(Math.floor(safe / 60)).padStart(2, "0")}.${String(Math.floor(safe % 60)).padStart(2, "0")}`;
}
