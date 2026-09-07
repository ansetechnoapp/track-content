"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import Image from "next/image";
import type { ChangeEvent, ClipboardEvent, DragEvent, KeyboardEvent, MutableRefObject } from "react";
import {
  ideaDraftToMarkdown,
  editableHtmlToMarkdown,
  markdownToIdeaDraft,
  parseIdeaDraft,
  renderSafeMarkdown,
  type DraftChecklistItem,
  type DraftCustomField,
  type DraftCustomFieldType,
  type DraftSource,
  type DraftSourceRole,
  type DraftStatus,
  type IdeaDraft,
} from "../domain/idea-draft";
import { useAppDispatch, useAppSelector } from "../store/hooks";
import { acceptIdeaDraft, createIdeaDraft, flushIdeaDrafts, importIdeaDrafts, mergeIdeaDrafts, promoteIdeaDraft, retryIdeaDraftCache, saveIdeaDraft } from "../store/idea-drafts-thunks";
import { attachIdeaDraftFile, readIdeaDraftFile, readIdeaDraftSnapshots, removeIdeaDraftFile } from "../store/idea-draft-files";
import { acceptTree } from "../store/workspace-thunks";
import { StudioContextBarSurface } from "./studio-context-bar";
import type { StudioRoute } from "../features/studio/studio-session";

const STATUS_OPTIONS: Array<{ value: DraftStatus | "all" | "trash"; label: string }> = [
  { value: "all", label: "Toutes" },
  { value: "brut", label: "Brut" },
  { value: "a_developper", label: "À développer" },
  { value: "a_mettre_au_propre", label: "À mettre au propre" },
  { value: "pret_pour_angle", label: "Prêt pour l’angle" },
  { value: "transformee", label: "Transformée" },
  { value: "archivee", label: "Archivées" },
  { value: "trash", label: "Corbeille" },
];

const STATUS_LABELS: Record<DraftStatus, string> = {
  brut: "Brut",
  a_developper: "À développer",
  a_mettre_au_propre: "À mettre au propre",
  pret_pour_angle: "Prêt pour l’angle",
  transformee: "Transformée",
  archivee: "Archivée",
};

const ROLE_LABELS: Record<DraftSourceRole, string> = {
  declencheur: "Déclencheur",
  exemple: "Exemple",
  contre_exemple: "Contre-exemple",
  a_verifier: "À vérifier",
};

const FIELD_LABELS: Record<DraftCustomFieldType, string> = {
  text: "Texte",
  url: "Lien",
  select: "Sélection",
  date: "Date",
  checkbox: "Case à cocher",
  tags: "Tags",
  checklist: "Checklist",
};

function formatDate(value: string) {
  try {
    return new Intl.DateTimeFormat("fr-FR", { day: "2-digit", month: "short", year: "numeric" }).format(new Date(value));
  } catch {
    return "Date inconnue";
  }
}

function formatBytes(size: number) {
  if (size < 1024) return `${size} o`;
  if (size < 1024 * 1024) return `${Math.round(size / 1024)} Ko`;
  return `${(size / (1024 * 1024)).toFixed(1)} Mo`;
}

function downloadFile(name: string, content: BlobPart, type: string) {
  const url = URL.createObjectURL(new Blob([content], { type }));
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = name;
  anchor.click();
  URL.revokeObjectURL(url);
}

function fieldText(field: DraftCustomField): string {
  if (field.type === "checkbox") return field.value === true ? "Oui" : "Non";
  if (field.type === "checklist") return `${(field.value as DraftChecklistItem[]).filter((item) => item.done).length}/${(field.value as DraftChecklistItem[]).length}`;
  if (Array.isArray(field.value)) return field.value.join(", ");
  return String(field.value || "");
}

function isMeaningful(draft: IdeaDraft) {
  return Boolean(
    (draft.title.trim() && !["Sans titre", "Nouvelle carte"].includes(draft.title.trim())) ||
      draft.description.trim() ||
      draft.bodyMarkdown.trim() ||
      draft.sources.length ||
      draft.tags.length ||
      draft.attachments.length ||
      draft.customFields.some((field) => fieldText(field).trim()),
  );
}

function safeClone(draft: IdeaDraft) {
  return structuredClone(draft);
}

type DraftProjectReference = {
  projectId: string;
  title: string;
  archivedAt?: string | null;
  niche?: string;
  format?: string;
};

function projectInitials(title: string) {
  const words = title.trim().split(/\s+/).filter(Boolean);
  if (!words.length) return "P";
  return words.slice(0, 2).map((word) => word[0]).join("").toLocaleUpperCase("fr-FR");
}

function projectMeta(project: DraftProjectReference) {
  return [project.niche, project.format].filter(Boolean).join(" · ") || "Projet de production";
}

function projectGroupKey(project: DraftProjectReference) {
  return `${project.title.trim().toLocaleLowerCase()}|${projectMeta(project).toLocaleLowerCase()}`;
}

export default function IdeaDraftsInbox({
  embedded = false,
  draftId = "",
  onNavigate,
}: {
  embedded?: boolean;
  draftId?: string;
  onNavigate?: (next: Partial<StudioRoute>) => void;
}) {
  const dispatch = useAppDispatch();
  const store = useAppSelector((state) => state.ideaDrafts);
  const workspace = useAppSelector((state) => state.workspace);
  const [editing, setEditing] = useState<IdeaDraft | null>(null);
  const [query, setQuery] = useState("");
  const [status, setStatus] = useState<DraftStatus | "all" | "trash">("all");
  const [sortMode, setSortMode] = useState<"recent" | "manual" | "title">("recent");
  const [density, setDensity] = useState<"compact" | "comfortable" | "list">("compact");
  const [showArchived, setShowArchived] = useState(false);
  const [visibleLimit, setVisibleLimit] = useState(48);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [templateOpen, setTemplateOpen] = useState(false);
  const [editorMode, setEditorMode] = useState<"write" | "preview" | "note">("write");
  const [notice, setNotice] = useState("");
  const [saving, setSaving] = useState(false);
  const [previewAttachment, setPreviewAttachment] = useState<{ name: string; url: string; mime: string } | null>(null);
  const [importing, setImporting] = useState(false);
  const saveTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const editingRef = useRef<IdeaDraft | null>(null);
  const previewUrlRef = useRef<string | null>(null);
  const draggedId = useRef<string | null>(null);
  const fileInput = useRef<HTMLInputElement | null>(null);
  const importInput = useRef<HTMLInputElement | null>(null);
  const searchInput = useRef<HTMLInputElement | null>(null);
  const undoStack = useRef<IdeaDraft[]>([]);

  const saveDraft = useCallback((draft: IdeaDraft) => {
    void dispatch(saveIdeaDraft(draft));
  }, [dispatch]);

  useEffect(() => {
    editingRef.current = editing;
  }, [editing]);

  useEffect(() => {
    previewUrlRef.current = previewAttachment?.url || null;
  }, [previewAttachment]);

  useEffect(() => {
    return () => {
      if (saveTimer.current) {
        clearTimeout(saveTimer.current);
        saveTimer.current = undefined;
      }
      if (editingRef.current) saveDraft(editingRef.current);
      if (previewUrlRef.current) URL.revokeObjectURL(previewUrlRef.current);
    };
  }, [saveDraft]);

  useEffect(() => {
    if (!draftId) return;
    const draft = store.drafts.find((item) => item.draftId === draftId);
    // The URL is the source of truth for the open modal; hydrate the local
    // editor state when a shareable draftId arrives or changes.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    if (draft && editing?.draftId !== draft.draftId) setEditing(safeClone(draft));
  }, [draftId, editing?.draftId, store.drafts]);

  useEffect(() => {
    function focusSearch(event: globalThis.KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        searchInput.current?.focus();
      }
    }
    document.addEventListener("keydown", focusSearch);
    return () => document.removeEventListener("keydown", focusSearch);
  }, []);

  const visibleDrafts = useMemo(() => {
    const search = query.trim().toLocaleLowerCase();
    return store.drafts
      .filter((draft) => status === "trash" ? Boolean(draft.deletedAt) : !draft.deletedAt)
      .filter((draft) => {
        if (status === "trash") return true;
        return status === "all" ? (showArchived || draft.status !== "archivee") : draft.status === status;
      })
      .filter((draft) => {
        if (!search) return true;
        const haystack = `${draft.title} ${draft.description} ${draft.bodyMarkdown} ${draft.tags.join(" ")} ${draft.sources.map((source) => `${source.title} ${source.url} ${source.note}`).join(" ")} ${draft.customFields.map((field) => `${field.label} ${fieldText(field)}`).join(" ")}`.toLocaleLowerCase();
        return haystack.includes(search);
      })
      .sort((a, b) => {
        if (sortMode === "title") return a.title.localeCompare(b.title, "fr");
        if (sortMode === "manual") return (b.pinned ? 1 : 0) - (a.pinned ? 1 : 0) || a.position - b.position;
        return (b.pinned ? 1 : 0) - (a.pinned ? 1 : 0) || b.updatedAt.localeCompare(a.updatedAt);
      });
  }, [query, showArchived, sortMode, status, store.drafts]);
  const listedDrafts = visibleDrafts.slice(0, visibleLimit);
  const trashCount = store.drafts.filter((draft) => Boolean(draft.deletedAt)).length;

  function setMessage(message: string) {
    setNotice(message);
    window.setTimeout(() => setNotice(""), 2600);
  }

  function navigateToDraft(id = "") {
    onNavigate?.({ environment: "inbox", draftId: id });
    if (!onNavigate) window.history.pushState(null, "", `/studio?environment=inbox${id ? `&draftId=${encodeURIComponent(id)}` : ""}`);
  }

  function openDraft(draft: IdeaDraft) {
    setEditing(safeClone(draft));
    setEditorMode("write");
    undoStack.current = [];
    navigateToDraft(draft.draftId);
  }

  function closeEditor() {
    if (editing) saveNow(editing);
    setEditing(null);
    if (previewAttachment) {
      URL.revokeObjectURL(previewAttachment.url);
      setPreviewAttachment(null);
    }
    navigateToDraft("");
  }

  function saveNow(draft: IdeaDraft) {
    if (saveTimer.current) {
      clearTimeout(saveTimer.current);
      saveTimer.current = undefined;
    }
    saveDraft(draft);
  }

  function mutateEditor(recipe: (draft: IdeaDraft) => IdeaDraft) {
    setEditing((current) => {
      if (!current) return current;
      undoStack.current = [safeClone(current), ...undoStack.current].slice(0, 50);
      const next = parseIdeaDraft(recipe(current));
      if (saveTimer.current) clearTimeout(saveTimer.current);
      saveTimer.current = setTimeout(() => {
        saveTimer.current = undefined;
        saveDraft(next);
      }, 350);
      return next;
    });
  }

  async function createDraft(template: "blank" | "video" | "observation" | "source") {
    const { draft } = await dispatch(createIdeaDraft(template)).unwrap();
    openDraft(draft);
    setTemplateOpen(false);
  }

  async function duplicateDraft(draft: IdeaDraft) {
    const { draft: next } = await dispatch(createIdeaDraft("blank")).unwrap();
    const duplicate = parseIdeaDraft({ ...safeClone(draft), ...next, title: `${draft.title} · copie`, status: "brut", promotedIdeaId: null, mergedIntoDraftId: null, archivedAt: null, deletedAt: null, revision: 0 });
    saveDraft(duplicate);
    openDraft(duplicate);
    setMessage("Copie créée.");
  }

  function archiveDraft(draft: IdeaDraft) {
    if (draft.status === "brut" || !isMeaningful(draft)) {
      setMessage(draft.status === "brut" ? "Passe d’abord la carte en « À mettre au propre » avant de l’archiver." : "Ajoute du contenu avant d’archiver cette carte.");
      return;
    }
    saveDraft(parseIdeaDraft({ ...draft, status: "archivee", archivedAt: new Date().toISOString() }));
    setMessage(`« ${draft.title || "Sans titre"} » a été archivée. Utilise « Voir archives » pour la retrouver.`);
  }

  function moveDraftToTrash(draft: IdeaDraft) {
    if (draft.deletedAt) return;
    saveDraft(parseIdeaDraft({ ...draft, deletedAt: new Date().toISOString() }));
    setMessage(`« ${draft.title || "Sans titre"} » a été placée dans la corbeille. Ouvre « Corbeille » puis « Restaurer » pour l’annuler.`);
  }

  function restoreDraft(draft: IdeaDraft) {
    saveDraft(parseIdeaDraft({ ...draft, status: "a_developper", archivedAt: null, deletedAt: null }));
    setMessage(`« ${draft.title || "Sans titre"} » a été restaurée dans les cartes actives.`);
  }

  function moveDraft(draft: IdeaDraft, direction: -1 | 1) {
    const index = visibleDrafts.findIndex((item) => item.draftId === draft.draftId);
    const target = visibleDrafts[index + direction];
    if (!target) return;
    const currentPosition = draft.position;
    const targetPosition = target.position;
    saveDraft(parseIdeaDraft({ ...draft, position: targetPosition }));
    saveDraft(parseIdeaDraft({ ...target, position: currentPosition }));
  }

  function toggleSelected(id: string) {
    setSelectedIds((current) => current.includes(id) ? current.filter((item) => item !== id) : [...current, id]);
  }

  async function mergeSelected() {
    if (selectedIds.length < 2) return;
    const expectedRevisions = Object.fromEntries(selectedIds.map((id) => [id, store.drafts.find((draft) => draft.draftId === id)?.revision ?? -1]));
    try {
      const merged = await dispatch(mergeIdeaDrafts({ draftId: selectedIds[0], ids: selectedIds, expectedRevisions })).unwrap();
      await dispatch(acceptIdeaDraft(merged)).unwrap();
      setSelectedIds([]);
      openDraft(merged);
      setMessage("Cartes fusionnées dans une nouvelle carte.");
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "Fusion impossible.");
    }
  }

  async function promote() {
    if (!editing) return;
    setSaving(true);
    try {
      saveNow(editing);
      const latestState = await dispatch(flushIdeaDrafts()).unwrap();
      const latest = latestState.drafts.find((draft) => draft.draftId === editing.draftId) || editing;
      setEditing(latest);
      const body = await dispatch(promoteIdeaDraft({ draftId: latest.draftId, expectedRevision: latest.revision })).unwrap();
      await dispatch(acceptIdeaDraft(body.draft)).unwrap();
      await dispatch(acceptTree(body.tree)).unwrap();
      setMessage("Carte transformée en idée. Le brouillon reste conservé.");
      setEditing(null);
      onNavigate?.({ environment: "idea", ideaId: body.tree.ideaId, draftId: "" });
      if (!onNavigate) window.history.pushState(null, "", `/studio?environment=idea&ideaId=${encodeURIComponent(body.tree.ideaId)}`);
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "Transformation impossible.");
    } finally {
      setSaving(false);
    }
  }

  async function copyContent(content: string, success: string) {
    try {
      await navigator.clipboard.writeText(content);
      setMessage(success);
    } catch {
      setMessage("La copie automatique n’est pas disponible.");
    }
  }

  function exportDraft(draft: IdeaDraft, format: "md" | "json") {
    const content = format === "md" ? ideaDraftToMarkdown(draft) : JSON.stringify(draft, null, 2);
    downloadFile(`${draft.draftId}.${format}`, content, format === "md" ? "text/markdown;charset=utf-8" : "application/json;charset=utf-8");
    setMessage(`Carte exportée en ${format.toUpperCase()}.`);
  }

  function exportAll(format: "md" | "json") {
    const content = format === "md" ? visibleDrafts.map(ideaDraftToMarkdown).join("\n\n---\n\n") : JSON.stringify({ schemaVersion: 1, exportedAt: new Date().toISOString(), drafts: visibleDrafts }, null, 2);
    downloadFile(`track-brouillons.${format}`, content, format === "md" ? "text/markdown;charset=utf-8" : "application/json;charset=utf-8");
    setMessage(`Export groupé ${format.toUpperCase()} prêt.`);
  }

  async function importFile(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    setImporting(true);
    try {
      const format = file.name.toLocaleLowerCase().endsWith(".md") ? "md" : "json";
      const content = await file.text();
      try {
        const imported = await dispatch(importIdeaDrafts({ format, content })).unwrap();
        for (const draft of imported) await dispatch(acceptIdeaDraft(draft)).unwrap();
        setMessage(`${imported.length} carte(s) importée(s).`);
        return;
      } catch (error) {
        const status = error instanceof Error && "status" in error ? (error as Error & { status?: unknown }).status : undefined;
        if (typeof status === "number" && status !== 503) throw error;
      }
      {
        const rawDrafts = format === "md"
          ? content.split(/\n\n---\n\n(?=---\n)/).filter(Boolean).map((chunk) => markdownToIdeaDraft(chunk))
          : (() => {
              const parsed = JSON.parse(content) as unknown;
              if (Array.isArray(parsed)) return parsed.map(parseIdeaDraft);
              if (parsed && typeof parsed === "object" && "drafts" in parsed && Array.isArray((parsed as { drafts?: unknown[] }).drafts)) return (parsed as { drafts: unknown[] }).drafts.map(parseIdeaDraft);
              return [parseIdeaDraft(parsed)];
            })();
        const localDrafts = rawDrafts.map((draft) => parseIdeaDraft({ ...draft, draftId: `import-${crypto.randomUUID()}`, revision: 0, promotedIdeaId: null, mergedIntoDraftId: null, archivedAt: null, deletedAt: null }));
        localDrafts.forEach(saveDraft);
        setMessage(`${localDrafts.length} carte(s) importée(s) localement · synchronisation en attente.`);
        return;
      }
    } catch (error) {
      setMessage(error instanceof Error ? error.message : "Import impossible.");
    } finally {
      setImporting(false);
    }
  }

  function dropDraft(event: DragEvent<HTMLElement>, target: IdeaDraft) {
    event.preventDefault();
    const sourceId = draggedId.current;
    draggedId.current = null;
    if (!sourceId || sourceId === target.draftId) return;
    const source = store.drafts.find((draft) => draft.draftId === sourceId);
    if (!source) return;
    saveDraft(parseIdeaDraft({ ...source, position: target.position - 0.5 }));
    setSortMode("manual");
  }

  return (
    <main className={`idea-drafts-inbox ${embedded ? "idea-drafts-embedded" : ""}`}>
      {embedded ? (
        <StudioContextBarSurface surface="inbox">
          <span className="studio-contextbar-label"><small>CAPTURE LIBRE</small><strong>{store.drafts.filter((draft) => !draft.deletedAt).length} cartes actives</strong></span>
          <span className="studio-contextbar-spacer" />
          <button type="button" className="studio-contextbar-action studio-contextbar-primary" onClick={() => setTemplateOpen((current) => !current)}>+ Nouvelle carte</button>
          <button type="button" className="studio-contextbar-action" onClick={() => setStatus("all")}>Toutes les cartes</button>
          <button type="button" className="studio-contextbar-action" onClick={() => setStatus("trash")}>Corbeille · {trashCount}</button>
          <button type="button" className="studio-contextbar-action" onClick={() => exportAll("md")}>Exporter</button>
        </StudioContextBarSurface>
      ) : null}
      <header className="idea-drafts-heading">
        <div>
          <p className="idea-drafts-eyebrow">00 · CAPTURER AVANT DE CLASSER</p>
          <h2>Écrire avant de choisir le bon angle.</h2>
          <p>Dépose une intuition, une source ou un texte long. La carte reste libre jusqu’au moment où tu veux la transformer en idée.</p>
        </div>
        <div className="idea-drafts-heading-actions">
          <span className="idea-drafts-count"><strong>{visibleDrafts.length}</strong> carte{visibleDrafts.length > 1 ? "s" : ""}</span>
          <button type="button" className="idea-drafts-primary" onClick={() => setTemplateOpen((current) => !current)}>+ Nouvelle carte</button>
        </div>
      </header>

      {templateOpen ? (
        <section className="idea-drafts-templates" aria-label="Modèles de nouvelle carte">
          <p>Commencer avec un modèle</p>
          {(["blank", "video", "observation", "source"] as const).map((template) => <button key={template} type="button" onClick={() => createDraft(template)}><strong>{template === "blank" ? "Carte vide" : template === "video" ? "Idée vidéo" : template === "observation" ? "Observation" : "Source à examiner"}</strong><small>{template === "blank" ? "Écrire sans structure imposée" : template === "video" ? "Départ pour une intuition de contenu" : template === "observation" ? "Conserver un fait ou un détail remarqué" : "Noter ce qui reste à vérifier"}</small></button>)}
        </section>
      ) : null}

      <section className="idea-drafts-toolbar" aria-label="Recherche et organisation des brouillons">
        <label className="idea-drafts-search"><span aria-hidden="true">⌕</span><input ref={searchInput} value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Rechercher une carte, un tag ou une source…" aria-label="Rechercher dans les brouillons" /><kbd>⌘ K</kbd></label>
        <label><span className="sr-only">Filtrer par statut</span><select value={status} onChange={(event) => setStatus(event.target.value as DraftStatus | "all" | "trash")}>{STATUS_OPTIONS.map((option) => <option value={option.value} key={option.value}>{option.label}</option>)}</select></label>
        <label><span className="sr-only">Trier</span><select value={sortMode} onChange={(event) => setSortMode(event.target.value as typeof sortMode)}><option value="recent">Plus récentes</option><option value="manual">Ordre manuel</option><option value="title">Titre</option></select></label>
        <button type="button" className={showArchived ? "is-active" : ""} onClick={() => setShowArchived((current) => !current)}>{showArchived ? "Masquer archives" : "Voir archives"}</button>
        <div className="idea-drafts-density" role="group" aria-label="Densité d’affichage">{(["compact", "comfortable", "list"] as const).map((mode) => <button type="button" key={mode} className={density === mode ? "active" : ""} aria-pressed={density === mode} onClick={() => setDensity(mode)}>{mode === "compact" ? "8×" : mode === "comfortable" ? "Confort" : "Liste"}</button>)}</div>
        <div className="idea-drafts-toolbar-end"><input ref={importInput} type="file" accept=".md,.json,application/json,text/markdown" onChange={(event) => void importFile(event)} hidden /><button type="button" onClick={() => importInput.current?.click()} disabled={importing}>{importing ? "Import…" : "Importer"}</button><button type="button" onClick={() => exportAll("json")}>JSON</button></div>
      </section>

      {status === "trash" ? <div className="idea-drafts-filter-hint idea-drafts-filter-hint-trash" role="note"><strong>Corbeille</strong><span>Ces cartes sont masquées des vues normales. Elles restent récupérables avec « Restaurer ».</span></div> : showArchived || status === "archivee" ? <div className="idea-drafts-filter-hint" role="note"><strong>Archives</strong><span>Les cartes archivées restent conservées et peuvent être restaurées.</span></div> : null}

      {selectedIds.length > 0 ? <div className="idea-drafts-selection" role="status"><strong>{selectedIds.length} sélectionnée{selectedIds.length > 1 ? "s" : ""}</strong><button type="button" onClick={() => void mergeSelected()} disabled={selectedIds.length < 2}>Fusionner</button>{status === "trash" ? <button type="button" onClick={() => { selectedIds.forEach((id) => { const draft = store.drafts.find((item) => item.draftId === id); if (draft) restoreDraft(draft); }); setSelectedIds([]); }}>Restaurer</button> : <button type="button" onClick={() => { selectedIds.forEach((id) => { const draft = store.drafts.find((item) => item.draftId === id); if (draft) archiveDraft(draft); }); setSelectedIds([]); }}>Archiver</button>}<button type="button" onClick={() => setSelectedIds([])}>Annuler</button></div> : null}

      {store.phase === "offline" ? <div className="idea-drafts-status idea-drafts-status-offline" role="status">Mode hors ligne · les cartes restent dans ce navigateur. {store.error}</div> : null}
      {store.cacheError ? <div className="idea-drafts-status idea-drafts-status-cache" role="status"><span>{store.cacheRepairing ? "Copie locale en réparation" : "Copie locale limitée"} · D1 reste accessible.</span><small>{store.cacheError.includes("autre onglet") ? "Ferme l’ancien onglet Track Content Studio ou recharge-le, puis une nouvelle tentative sera faite automatiquement." : "Les cartes restent visibles et la synchronisation D1 continue. Une nouvelle tentative sera faite automatiquement."}</small><button type="button" onClick={() => void dispatch(retryIdeaDraftCache())}>Réessayer maintenant</button></div> : null}
      {store.phase === "conflict" ? <div className="idea-drafts-status idea-drafts-status-conflict" role="alert">Une carte a été modifiée dans un autre onglet. Ouvre-la pour choisir la version locale ou distante.</div> : null}
      {!store.hydrated ? <div className="idea-drafts-empty"><strong>Ouverture de la boîte de brouillons…</strong><span>Les cartes existantes vont apparaître ici.</span></div> : visibleDrafts.length === 0 ? <div className="idea-drafts-empty"><strong>{status === "trash" ? (query ? "Aucune carte ne correspond." : "La corbeille est vide.") : query ? "Aucune carte ne correspond." : "Aucun brouillon pour le moment."}</strong><span>{status === "trash" ? (query ? "Essaie un autre mot ou réinitialise le filtre." : "Les cartes placées ici pourront être restaurées à tout moment.") : query ? "Essaie un autre mot ou réinitialise le filtre." : "Crée une carte et dépose ta première idée sans la forcer dans un angle."}</span>{status === "trash" ? <button type="button" className="idea-drafts-primary" onClick={() => setStatus("all")}>Retourner aux cartes</button> : <button type="button" className="idea-drafts-primary" onClick={() => createDraft("blank")}>Créer une carte</button>}</div> : <div className={`idea-drafts-grid density-${density}`} role="list" aria-label="Cartes de brouillon">{listedDrafts.map((draft) => <DraftCard key={draft.draftId} draft={draft} allDrafts={store.drafts} selected={selectedIds.includes(draft.draftId)} onSelect={() => toggleSelected(draft.draftId)} onOpen={() => openDraft(draft)} onDuplicate={() => duplicateDraft(draft)} onArchive={() => archiveDraft(draft)} onRestore={() => restoreDraft(draft)} onTrash={() => moveDraftToTrash(draft)} onMove={(direction) => moveDraft(draft, direction)} onTogglePin={() => saveDraft(parseIdeaDraft({ ...draft, pinned: !draft.pinned }))} onDragStart={() => { draggedId.current = draft.draftId; }} onDrop={(event) => dropDraft(event, draft)} />)}</div>}
      {visibleDrafts.length > visibleLimit ? <button type="button" className="idea-drafts-load-more" onClick={() => setVisibleLimit((current) => current + 48)}>Afficher {Math.min(48, visibleDrafts.length - visibleLimit)} cartes supplémentaires</button> : null}
      <footer className="idea-drafts-footer"><span>Autosauvegarde locale + synchronisation D1 des cartes</span><span>{store.pending ? `${store.pending} modification${store.pending > 1 ? "s" : ""} en attente` : store.phase === "synced" ? "Toutes les cartes sont enregistrées" : ""}</span></footer>

      {editing && typeof document !== "undefined" ? createPortal(<DraftEditor draft={editing} saving={saving || store.phase === "saving"} editorMode={editorMode} setEditorMode={setEditorMode} projects={workspace.projects} onChange={mutateEditor} onClose={closeEditor} onSave={() => saveNow(editing)} onPromote={() => void promote()} onCopy={(content, message) => void copyContent(content, message)} onExport={exportDraft} fileInput={fileInput} previewAttachment={previewAttachment} setPreviewAttachment={setPreviewAttachment} onAttach={async (file) => { try { const next = await attachIdeaDraftFile(editing, file); setEditing(next); setMessage("Pièce jointe ajoutée localement."); } catch (error) { setMessage(error instanceof Error ? error.message : "Pièce jointe refusée."); } }} onRemoveAttachment={async (id) => { const next = await removeIdeaDraftFile(editing, id); setEditing(next); }} onUndo={() => { const previous = undoStack.current.shift(); if (previous) { setEditing(previous); saveNow(previous); } }} onSnapshots={async () => { const snapshots = await readIdeaDraftSnapshots(editing.draftId); if (snapshots[0]) { setEditing(snapshots[0]); setMessage(`Version du ${formatDate(snapshots[0].updatedAt)} restaurée.`); } }} notice={notice} />, document.querySelector<HTMLElement>(".studio-shell") || document.body) : null}
      {notice && !editing ? <div className="idea-drafts-toast" role="status">{notice}</div> : null}
    </main>
  );
}

function DraftCard({
  draft,
  allDrafts,
  selected,
  onSelect,
  onOpen,
  onDuplicate,
  onArchive,
  onRestore,
  onTrash,
  onMove,
  onTogglePin,
  onDragStart,
  onDrop,
}: {
  draft: IdeaDraft;
  allDrafts: IdeaDraft[];
  selected: boolean;
  onSelect: () => void;
  onOpen: () => void;
  onDuplicate: () => void;
  onArchive: () => void;
  onRestore: () => void;
  onTrash: () => void;
  onMove: (direction: -1 | 1) => void;
  onTogglePin: () => void;
  onDragStart: () => void;
  onDrop: (event: DragEvent<HTMLElement>) => void;
}) {
  const duplicate = allDrafts.some((other) => other.draftId !== draft.draftId && (other.title.trim().toLocaleLowerCase() === draft.title.trim().toLocaleLowerCase() || draft.sources.some((source) => source.url && other.sources.some((item) => item.url === source.url))));
  const inTrash = Boolean(draft.deletedAt);
  const title = draft.title.trim() && draft.title.trim() !== "Nouvelle carte" ? draft.title.trim() : "Sans titre";
  const visibleFields = draft.customFields.filter((field) => field.showOnCard && fieldText(field));
  // The card itself is a keyboard-operable drag target; nested action buttons
  // keep the individual commands discoverable to assistive technology.
  // eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/no-noninteractive-tabindex
  return <article className={`idea-draft-card ${draft.pinned ? "is-pinned" : ""} ${selected ? "is-selected" : ""} ${inTrash ? "is-deleted" : ""}`} role="listitem" tabIndex={0} draggable={!inTrash} onDragStart={onDragStart} onDragOver={(event) => event.preventDefault()} onDrop={onDrop} onKeyDown={(event: KeyboardEvent<HTMLElement>) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); onOpen(); } }}>
    <div className="idea-draft-card-top"><label className="idea-draft-check"><input type="checkbox" checked={selected} onChange={onSelect} aria-label={`Sélectionner ${title}`} /><span /></label><span className={`idea-draft-status ${inTrash ? "status-trash" : `status-${draft.status}`}`}>{inTrash ? "Dans la corbeille" : STATUS_LABELS[draft.status]}</span><button type="button" className="idea-draft-pin" onClick={onTogglePin} aria-label={draft.pinned ? "Désépingler la carte" : "Épingler la carte"}>{draft.pinned ? "★" : "☆"}</button></div>
    <button type="button" className="idea-draft-card-open" onClick={onOpen}><span className="idea-draft-card-index">{draft.attachments.length ? `${draft.attachments.length} fichier${draft.attachments.length > 1 ? "s" : ""}` : formatDate(draft.updatedAt)}</span><strong>{title}</strong><span className="idea-draft-card-description">{draft.description || draft.bodyMarkdown.replace(/[#*_>`]/g, "").slice(0, 160) || "Carte encore vide : ouvre-la pour commencer."}</span></button>
    {draft.sources.length ? <div className="idea-draft-card-source"><span aria-hidden="true">↗</span><span>{draft.sources[0].title || draft.sources[0].url || "Source"}</span>{draft.sources.length > 1 ? <b>+{draft.sources.length - 1}</b> : null}</div> : <div className="idea-draft-card-source is-empty"><span aria-hidden="true">—</span><span>Aucune source liée</span></div>}
    {draft.tags.length ? <div className="idea-draft-card-tags">{draft.tags.slice(0, 3).map((tag) => <span key={tag}>#{tag}</span>)}{draft.tags.length > 3 ? <span>+{draft.tags.length - 3}</span> : null}</div> : null}
    {visibleFields.slice(0, 2).map((field) => <div className="idea-draft-card-field" key={field.id}><small>{field.label}</small><span>{fieldText(field)}</span></div>)}
    {duplicate ? <div className="idea-draft-duplicate" role="note"><span aria-hidden="true">!</span><span>Doublon possible</span></div> : null}
    <div className={`idea-draft-card-actions ${inTrash ? "is-trash" : "has-trash"}`}><button type="button" onClick={onOpen}>Ouvrir</button><button type="button" onClick={onDuplicate} aria-label={`Copier ${title}`}>Copier</button><button type="button" onClick={inTrash || draft.status === "archivee" ? onRestore : onArchive}>{inTrash || draft.status === "archivee" ? "Restaurer" : "Archiver"}</button>{!inTrash ? <button className="idea-draft-trash-action" type="button" onClick={onTrash} aria-label={`Placer « ${title} » dans la corbeille`} title="La carte sera masquée des vues normales mais restera restaurable.">Placer dans la corbeille</button> : null}{!inTrash ? <div className="idea-draft-card-reorder" aria-label="Réorganiser la carte"><span>Ordre</span><button type="button" onClick={() => onMove(-1)} aria-label="Déplacer vers le haut" title="Déplacer vers le haut">↑</button><button type="button" onClick={() => onMove(1)} aria-label="Déplacer vers le bas" title="Déplacer vers le bas">↓</button></div> : null}</div>
  </article>;
}

function editableBlockFromSelection(root: HTMLElement): HTMLElement | null {
  const selection = window.getSelection();
  const anchor = selection?.anchorNode;
  if (!anchor) return null;
  const element = anchor.nodeType === 1 ? anchor as HTMLElement : anchor.parentElement;
  const block = element?.closest("p,div,h2,h3,h4,blockquote,li");
  if (!(block instanceof HTMLElement) || !root.contains(block)) return null;
  return block === root && root.childElementCount > 0 ? null : block;
}

function placeCaretAtEnd(element: HTMLElement) {
  const selection = window.getSelection();
  if (!selection) return;
  const range = document.createRange();
  range.selectNodeContents(element);
  range.collapse(false);
  selection.removeAllRanges();
  selection.addRange(range);
}

function applyBlockMarkdownShortcut(root: HTMLElement): boolean {
  const block = editableBlockFromSelection(root);
  if (!block || !["P", "DIV"].includes(block.tagName)) return false;
  const marker = (block.textContent || "").trim();
  const tag = marker === "#" ? "h2" : marker === "##" ? "h3" : marker === "###" ? "h4" : marker === ">" ? "blockquote" : "";
  if (tag) {
    const replacement = document.createElement(tag);
    if (block === root) root.replaceChildren(replacement);
    else block.replaceWith(replacement);
    placeCaretAtEnd(replacement);
    return true;
  }
  if (marker === "-") {
    const list = document.createElement("ul");
    const item = document.createElement("li");
    list.appendChild(item);
    if (block === root) root.replaceChildren(list);
    else block.replaceWith(list);
    placeCaretAtEnd(item);
    return true;
  }
  return false;
}

function applyInlineMarkdownShortcut(root: HTMLElement): boolean {
  const selection = window.getSelection();
  if (!selection?.rangeCount || !selection.isCollapsed || !selection.anchorNode || selection.anchorNode.nodeType !== 3) return false;
  const textNode = selection.anchorNode as Text;
  if (!root.contains(textNode)) return false;
  const parent = textNode.parentElement;
  if (!parent || ["STRONG", "B", "CODE", "A"].includes(parent.tagName)) return false;
  const before = textNode.data.slice(0, selection.anchorOffset);
  const after = textNode.data.slice(selection.anchorOffset);
  const match = before.match(/\*\*([^*\n]+)\*\*$|`([^`\n]+)`$|\[([^\]\n]+)\]\((https?:\/\/[^\s)]+)\)$/);
  if (!match) return false;
  const start = before.length - match[0].length;
  const fragment = document.createDocumentFragment();
  if (start) fragment.append(document.createTextNode(before.slice(0, start)));
  const element = document.createElement(match[1] ? "strong" : match[2] ? "code" : "a");
  element.textContent = match[1] || match[2] || match[3] || "";
  if (match[4]) {
    element.setAttribute("href", match[4]);
    element.setAttribute("target", "_blank");
    element.setAttribute("rel", "noreferrer");
  }
  fragment.append(element);
  if (after) fragment.append(document.createTextNode(after));
  textNode.replaceWith(fragment);
  const nextSelection = window.getSelection();
  if (nextSelection) {
    const range = document.createRange();
    range.setStartAfter(element);
    range.collapse(true);
    nextSelection.removeAllRanges();
    nextSelection.addRange(range);
  }
  return true;
}

function FullscreenMarkdownNoteEditor({
  draft,
  onChange,
}: {
  draft: IdeaDraft;
  onChange: (recipe: (draft: IdeaDraft) => IdeaDraft) => void;
}) {
  const bodyRef = useRef<HTMLDivElement | null>(null);
  const renderedMarkdown = useRef<string | null>(null);

  useEffect(() => {
    const body = bodyRef.current;
    if (!body || renderedMarkdown.current === draft.bodyMarkdown) return;
    body.innerHTML = draft.bodyMarkdown ? renderSafeMarkdown(draft.bodyMarkdown) : "";
    renderedMarkdown.current = draft.bodyMarkdown;
  }, [draft.bodyMarkdown]);

  useEffect(() => {
    bodyRef.current?.focus();
  }, []);

  function syncBody() {
    const body = bodyRef.current;
    if (!body) return;
    const nextMarkdown = editableHtmlToMarkdown(body);
    renderedMarkdown.current = nextMarkdown;
    onChange((current) => current.bodyMarkdown === nextMarkdown ? current : { ...current, bodyMarkdown: nextMarkdown });
  }

  function handleInput() {
    const body = bodyRef.current;
    if (!body) return;
    applyInlineMarkdownShortcut(body);
    syncBody();
  }

  function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "b") {
      event.preventDefault();
      document.execCommand("bold");
      syncBody();
      return;
    }
    if (event.key === " " && bodyRef.current && applyBlockMarkdownShortcut(bodyRef.current)) {
      event.preventDefault();
      syncBody();
    }
  }

  function handlePaste(event: ClipboardEvent<HTMLDivElement>) {
    event.preventDefault();
    const text = event.clipboardData.getData("text/plain");
    if (!text) return;
    document.execCommand("insertText", false, text);
    syncBody();
  }

  return <div className="idea-draft-note-screen"><article className="idea-draft-note-paper" aria-label={`Note Markdown ${draft.title || "sans titre"}`}>
    <input className="idea-draft-note-title" value={draft.title} onChange={(event) => onChange((current) => ({ ...current, title: event.target.value }))} aria-label="Titre de la note" placeholder="Sans titre" />
    <div ref={bodyRef} className="idea-draft-note-editor" contentEditable suppressContentEditableWarning role="textbox" tabIndex={0} aria-multiline="true" aria-label="Contenu Markdown de la note" data-placeholder="Écris ici…" onInput={handleInput} onKeyDown={handleKeyDown} onPaste={handlePaste} />
  </article></div>;
}

function DraftEditor({
  draft,
  saving,
  editorMode,
  setEditorMode,
  projects,
  onChange,
  onClose,
  onSave,
  onPromote,
  onCopy,
  onExport,
  fileInput,
  previewAttachment,
  setPreviewAttachment,
  onAttach,
  onRemoveAttachment,
  onUndo,
  onSnapshots,
  notice,
}: {
  draft: IdeaDraft;
  saving: boolean;
  editorMode: "write" | "preview" | "note";
  setEditorMode: (mode: "write" | "preview" | "note") => void;
  projects: DraftProjectReference[];
  onChange: (recipe: (draft: IdeaDraft) => IdeaDraft) => void;
  onClose: () => void;
  onSave: () => void;
  onPromote: () => void;
  onCopy: (content: string, message: string) => void;
  onExport: (draft: IdeaDraft, format: "md" | "json") => void;
  fileInput: MutableRefObject<HTMLInputElement | null>;
  previewAttachment: { name: string; url: string; mime: string } | null;
  setPreviewAttachment: (value: { name: string; url: string; mime: string } | null) => void;
  onAttach: (file: File) => void;
  onRemoveAttachment: (id: string) => void;
  onUndo: () => void;
  onSnapshots: () => void;
  notice: string;
}) {
  const [newTag, setNewTag] = useState("");
  const [newFieldType, setNewFieldType] = useState<DraftCustomFieldType>("text");
  const [projectQuery, setProjectQuery] = useState("");
  const [expandedProjectGroups, setExpandedProjectGroups] = useState<string[]>([]);
  const [focused, setFocused] = useState(false);
  const titleRef = useRef<HTMLInputElement | null>(null);

  const uniqueProjects = useMemo(() => {
    const seen = new Set<string>();
    return projects.filter((project) => {
      if (seen.has(project.projectId)) return false;
      seen.add(project.projectId);
      return true;
    });
  }, [projects]);
  const selectedProjects = useMemo(() => uniqueProjects.filter((project) => draft.projectIds.includes(project.projectId)), [draft.projectIds, uniqueProjects]);
  const activeProjects = useMemo(() => uniqueProjects.filter((project) => !project.archivedAt), [uniqueProjects]);
  const availableProjects = useMemo(() => {
    const search = projectQuery.trim().toLocaleLowerCase();
    return activeProjects
      .filter((project) => !draft.projectIds.includes(project.projectId))
      .filter((project) => !search || `${project.title} ${project.niche || ""} ${project.format || ""}`.toLocaleLowerCase().includes(search));
  }, [activeProjects, draft.projectIds, projectQuery]);
  const availableProjectGroups = useMemo(() => {
    const groups = new Map<string, DraftProjectReference[]>();
    availableProjects.forEach((project) => {
      const key = projectGroupKey(project);
      groups.set(key, [...(groups.get(key) || []), project]);
    });
    return [...groups.entries()].map(([key, groupedProjects]) => ({ key, projects: groupedProjects }));
  }, [availableProjects]);

  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    titleRef.current?.focus();
    return () => previous?.focus?.();
  }, []);

  useEffect(() => {
    const roots = [document.documentElement, document.body];
    const previous = roots.map((root) => ({ overflow: root.style.overflow, overscrollBehavior: root.style.overscrollBehavior }));
    roots.forEach((root) => {
      root.style.overflow = "hidden";
      root.style.overscrollBehavior = "none";
    });
    return () => {
      roots.forEach((root, index) => {
        root.style.overflow = previous[index].overflow;
        root.style.overscrollBehavior = previous[index].overscrollBehavior;
      });
    };
  }, []);

  useEffect(() => {
    function onKey(event: globalThis.KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        if (editorMode === "note") setEditorMode("write");
        else onClose();
        return;
      }
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") { event.preventDefault(); onSave(); }
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "z") { event.preventDefault(); onUndo(); }
    }
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [editorMode, onClose, onSave, onUndo, setEditorMode]);

  function addTag() {
    const tag = newTag.trim().replace(/^#/, "");
    if (!tag || draft.tags.includes(tag)) return;
    onChange((current) => ({ ...current, tags: [...current.tags, tag] }));
    setNewTag("");
  }

  function addSource() {
    const source: DraftSource = { id: `source-${crypto.randomUUID()}`, title: "Nouvelle source", url: "", platform: "Autre", role: "a_verifier", note: "" };
    onChange((current) => ({ ...current, sources: [...current.sources, source] }));
  }

  function addField() {
    const value: DraftCustomField["value"] = newFieldType === "checkbox" ? false : newFieldType === "tags" ? [] : newFieldType === "checklist" ? [] : "";
    onChange((current) => ({ ...current, customFields: [...current.customFields, { id: `field-${crypto.randomUUID()}`, label: `Nouveau champ · ${FIELD_LABELS[newFieldType]}`, type: newFieldType, value, options: newFieldType === "select" ? ["Option 1", "Option 2"] : undefined, showOnCard: true }] }));
  }

  async function previewFile(attachment: IdeaDraft["attachments"][number]) {
    const file = await readIdeaDraftFile(draft, attachment.id);
    if (!file) return;
    if (previewAttachment) URL.revokeObjectURL(previewAttachment.url);
    setPreviewAttachment({ name: attachment.name, mime: attachment.mime, url: URL.createObjectURL(file) });
  }

  function updateField(fieldId: string, patch: Partial<DraftCustomField>) {
    onChange((current) => ({ ...current, customFields: current.customFields.map((field) => field.id === fieldId ? { ...field, ...patch } : field) }));
  }

  function toggleProject(projectId: string, checked: boolean) {
    onChange((current) => ({ ...current, projectIds: checked ? [...new Set([...current.projectIds, projectId])] : current.projectIds.filter((id) => id !== projectId) }));
  }

  if (editorMode === "note") {
    return <div className="idea-draft-modal-backdrop idea-draft-note-backdrop" role="presentation"><section className="idea-draft-modal idea-draft-modal-note-mode" role="dialog" aria-modal="true" aria-label={`Édition de la note ${draft.title || "sans titre"}`}><FullscreenMarkdownNoteEditor draft={draft} onChange={onChange} /></section></div>;
  }

  return <div className="idea-draft-modal-backdrop" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}><section className="idea-draft-modal" role="dialog" aria-modal="true" aria-labelledby="idea-draft-editor-title">
    <header className="idea-draft-modal-header"><div><span className="idea-draft-modal-kicker">CARTE DE BROUILLON · {draft.revision ? `VERSION ${draft.revision}` : "NON ENCORE SYNCHRONISÉE"}</span><h2 id="idea-draft-editor-title">{draft.title || "Sans titre"}</h2></div><div className="idea-draft-modal-header-actions"><span className={`idea-draft-save-state ${saving ? "is-saving" : ""}`}><i />{saving ? "Sauvegarde…" : "Enregistré localement"}</span><button type="button" onClick={onClose} aria-label="Fermer la carte">×</button></div></header>
    <div className="idea-draft-modal-body"><aside className="idea-draft-editor-sidebar">
      <label><span>Titre</span><input ref={titleRef} value={draft.title} onChange={(event) => onChange((current) => ({ ...current, title: event.target.value }))} onFocus={() => setFocused(true)} onBlur={() => setFocused(false)} /></label>
      <label><span>Mini-description</span><textarea value={draft.description} onChange={(event) => onChange((current) => ({ ...current, description: event.target.value }))} rows={4} placeholder="Ce que cette carte contient en une phrase…" /></label>
      <label><span>Statut</span><select value={draft.status} onChange={(event) => onChange((current) => ({ ...current, status: event.target.value as DraftStatus, archivedAt: event.target.value === "archivee" ? new Date().toISOString() : null }))}>{STATUS_OPTIONS.filter((option) => option.value !== "all" && option.value !== "trash").map((option) => <option value={option.value} key={option.value}>{option.label}</option>)}</select></label>
      <fieldset className="idea-draft-editor-section"><legend>Tags</legend><div className="idea-draft-tag-editor">{draft.tags.map((tag) => <button type="button" key={tag} onClick={() => onChange((current) => ({ ...current, tags: current.tags.filter((item) => item !== tag) }))}>#{tag} ×</button>)}<input value={newTag} onChange={(event) => setNewTag(event.target.value)} onKeyDown={(event) => { if (event.key === "Enter") { event.preventDefault(); addTag(); } }} placeholder="Ajouter un tag" /></div></fieldset>
      <fieldset className="idea-draft-editor-section idea-draft-projects-section"><legend>Contexte de la carte</legend>
        <div className="idea-draft-projects-intro"><span className="idea-draft-projects-intro-icon" aria-hidden="true">↗</span><div><strong>Où cette carte doit-elle vivre&nbsp;?</strong><small>Relie-la aux projets qui pourront réutiliser cette idée.</small></div></div>
        <div className="idea-draft-projects-summary"><div className="idea-draft-projects-summary-heading"><span>Liés à cette carte</span><strong>{selectedProjects.length}</strong></div>{selectedProjects.length ? <div className="idea-draft-selected-projects" aria-label="Projets liés à cette carte">{selectedProjects.map((project) => <div className="idea-draft-selected-project" key={project.projectId}><span className="idea-draft-project-avatar" aria-hidden="true">{projectInitials(project.title)}</span><span className="idea-draft-selected-project-copy" title={project.title}><strong>{project.title}</strong><small>{project.archivedAt ? "Projet archivé" : projectMeta(project)}</small></span><button type="button" onClick={() => toggleProject(project.projectId, false)} aria-label={`Retirer ${project.title}`}>×</button></div>)}</div> : <p className="idea-draft-projects-empty">Aucun projet lié. Fais un choix quand le sujet commencera à prendre forme.</p>}</div>
        <div className="idea-draft-project-search"><span aria-hidden="true">⌕</span><input value={projectQuery} onChange={(event) => setProjectQuery(event.target.value)} placeholder="Rechercher un projet…" aria-label="Rechercher un projet à relier" />{projectQuery ? <button type="button" onClick={() => setProjectQuery("")} aria-label="Effacer la recherche">×</button> : null}</div>
        <div className="idea-draft-project-picker-heading"><span>{projectQuery ? "Résultats" : "Projets actifs"}</span><small>{availableProjects.length} disponible{availableProjects.length > 1 ? "s" : ""}</small></div>
        <div className="idea-draft-project-picker" role="list" aria-label="Projets actifs disponibles">{availableProjectGroups.map((group) => group.projects.length === 1 ? <label className="idea-draft-project-option" key={group.key}><input type="checkbox" checked={false} onChange={(event) => toggleProject(group.projects[0].projectId, event.target.checked)} /><span className="idea-draft-project-avatar" aria-hidden="true">{projectInitials(group.projects[0].title)}</span><span className="idea-draft-project-option-copy" title={group.projects[0].title}><strong>{group.projects[0].title}</strong><small>{projectMeta(group.projects[0])}</small></span><span className="idea-draft-project-option-add" aria-hidden="true">+</span></label> : <div className="idea-draft-project-group" key={group.key}><button type="button" className="idea-draft-project-group-toggle" aria-expanded={expandedProjectGroups.includes(group.key)} onClick={() => setExpandedProjectGroups((current) => current.includes(group.key) ? current.filter((key) => key !== group.key) : [...current, group.key])}><span className="idea-draft-project-avatar" aria-hidden="true">{projectInitials(group.projects[0].title)}</span><span className="idea-draft-project-option-copy" title={group.projects[0].title}><strong>{group.projects[0].title}</strong><small>{group.projects.length} projets portent ce nom · {projectMeta(group.projects[0])}</small></span><span className="idea-draft-project-option-add" aria-hidden="true">{expandedProjectGroups.includes(group.key) ? "−" : "+"}</span></button>{expandedProjectGroups.includes(group.key) ? <div className="idea-draft-project-group-children">{group.projects.map((project, index) => <label className="idea-draft-project-option is-nested" key={project.projectId}><input type="checkbox" checked={false} onChange={(event) => toggleProject(project.projectId, event.target.checked)} /><span className="idea-draft-project-avatar" aria-hidden="true">{index + 1}</span><span className="idea-draft-project-option-copy" title={project.title}><strong>Copie {index + 1}</strong><small>{projectMeta(project)}</small></span><span className="idea-draft-project-option-add" aria-hidden="true">+</span></label>)}</div> : null}</div>)}{!activeProjects.length ? <p className="idea-draft-projects-empty">Aucun projet actif pour le moment. Crée d’abord un projet dans Production.</p> : null}{activeProjects.length > 0 && !availableProjects.length ? <p className="idea-draft-projects-empty">{projectQuery ? "Aucun projet ne correspond à cette recherche." : "Tous les projets actifs sont déjà liés."}</p> : null}</div>
        {selectedProjects.length ? <button type="button" className="idea-draft-projects-clear" onClick={() => onChange((current) => ({ ...current, projectIds: [] }))}>Retirer tous les liens</button> : null}
      </fieldset>
      <div className="idea-draft-editor-links"><button type="button" onClick={() => onCopy(ideaDraftToMarkdown(draft), "Markdown copié.")}>Copier Markdown</button><button type="button" onClick={() => onExport(draft, "md")}>Télécharger .md</button><button type="button" onClick={() => onExport(draft, "json")}>Télécharger JSON</button><button type="button" onClick={onUndo}>Annuler (⌘Z)</button><button type="button" onClick={onSnapshots}>Restaurer une version</button></div>
    </aside><div className="idea-draft-editor-main">
      <div className="idea-draft-editor-toolbar"><div className="idea-draft-mode-tabs" aria-label="Modes d’affichage du Markdown"><button type="button" className={editorMode === "write" ? "active" : ""} onClick={() => setEditorMode("write")}>Écrire</button><button type="button" onClick={() => setEditorMode("note")} title="Afficher le Markdown rendu dans une note" aria-label="Vue réelle du Markdown dans une note">Vue note</button><button type="button" className={editorMode === "preview" ? "active" : ""} onClick={() => setEditorMode("preview")}>Aperçu sécurisé</button></div><span>{draft.bodyMarkdown.length.toLocaleString("fr-FR")} caractères</span></div>
      {editorMode === "write" ? <textarea className="idea-draft-markdown-input" value={draft.bodyMarkdown} onChange={(event) => onChange((current) => ({ ...current, bodyMarkdown: event.target.value }))} placeholder="# Mon intuition\n\nÉcris ici tout ce que tu veux conserver…" aria-label="Contenu Markdown de la carte" /> : <div className="idea-draft-markdown-preview" dangerouslySetInnerHTML={{ __html: renderSafeMarkdown(draft.bodyMarkdown || "Aucun contenu à prévisualiser.") }} />}
      <section className="idea-draft-sources-editor"><div className="idea-draft-section-heading"><div><span>SOURCES</span><h3>{draft.sources.length} source{draft.sources.length > 1 ? "s" : ""}</h3></div><button type="button" onClick={addSource}>+ Ajouter une source</button></div>{draft.sources.map((source) => <div className="idea-draft-source-editor" key={source.id}><input value={source.title} onChange={(event) => onChange((current) => ({ ...current, sources: current.sources.map((item) => item.id === source.id ? { ...item, title: event.target.value } : item) }))} placeholder="Titre de la source" /><input value={source.url} onChange={(event) => onChange((current) => ({ ...current, sources: current.sources.map((item) => item.id === source.id ? { ...item, url: event.target.value } : item) }))} placeholder="https://…" inputMode="url" /><select value={source.role} onChange={(event) => onChange((current) => ({ ...current, sources: current.sources.map((item) => item.id === source.id ? { ...item, role: event.target.value as DraftSourceRole } : item) }))}>{Object.entries(ROLE_LABELS).map(([value, label]) => <option value={value} key={value}>{label}</option>)}</select><textarea value={source.note} onChange={(event) => onChange((current) => ({ ...current, sources: current.sources.map((item) => item.id === source.id ? { ...item, note: event.target.value } : item) }))} placeholder="Pourquoi cette source est utile…" rows={2} /><button type="button" onClick={() => onChange((current) => ({ ...current, sources: current.sources.filter((item) => item.id !== source.id) }))}>Retirer</button></div>)}</section>
      <section className="idea-draft-fields-editor"><div className="idea-draft-section-heading"><div><span>CHAMPS PERSONNALISÉS</span><h3>{draft.customFields.length} champ{draft.customFields.length > 1 ? "s" : ""}</h3></div><div><select value={newFieldType} onChange={(event) => setNewFieldType(event.target.value as DraftCustomFieldType)} aria-label="Type du nouveau champ">{Object.entries(FIELD_LABELS).map(([value, label]) => <option value={value} key={value}>{label}</option>)}</select><button type="button" onClick={addField}>+ Ajouter</button></div></div>{draft.customFields.map((field) => <CustomFieldEditor field={field} key={field.id} onChange={(patch) => updateField(field.id, patch)} onRemove={() => onChange((current) => ({ ...current, customFields: current.customFields.filter((item) => item.id !== field.id) }))} />)}</section>
      <section className="idea-draft-attachments-editor"><div className="idea-draft-section-heading"><div><span>PIÈCES JOINTES LOCALES</span><h3>{draft.attachments.length} fichier{draft.attachments.length > 1 ? "s" : ""}</h3></div><div><input ref={fileInput} type="file" hidden onChange={(event) => { const file = event.target.files?.[0]; event.target.value = ""; if (file) onAttach(file); }} /><button type="button" onClick={() => fileInput.current?.click()}>+ Joindre un fichier</button></div></div><small>Tout type de fichier · 25 Mo maximum · conservé sur cette machine</small>{draft.attachments.map((attachment) => <div className="idea-draft-attachment-row" key={attachment.id}><span className="idea-draft-attachment-icon">{attachment.mime.startsWith("image/") ? "▧" : "□"}</span><span><strong>{attachment.name}</strong><small>{attachment.mime} · {formatBytes(attachment.size)}</small></span><button type="button" onClick={() => void previewFile(attachment)}>Aperçu</button><button type="button" onClick={async () => { const file = await readIdeaDraftFile(draft, attachment.id); if (file) downloadFile(attachment.name, file, attachment.mime); }}>Télécharger</button><button type="button" onClick={() => onRemoveAttachment(attachment.id)}>Retirer</button></div>)}{previewAttachment ? <div className="idea-draft-attachment-preview"><button type="button" onClick={() => { URL.revokeObjectURL(previewAttachment.url); setPreviewAttachment(null); }}>Fermer l’aperçu</button>{previewAttachment.mime.startsWith("image/") ? <Image src={previewAttachment.url} alt={previewAttachment.name} width={960} height={540} unoptimized /> : <p>Le fichier <strong>{previewAttachment.name}</strong> est disponible au téléchargement. Aucun contenu n’est exécuté dans le studio.</p>}</div> : null}</section>
    </div></div>
    <footer className="idea-draft-modal-footer"><span>{focused ? "Édition en cours" : notice || "Les modifications sont enregistrées automatiquement."}</span><div><button type="button" onClick={onClose}>Fermer</button><button type="button" className="idea-drafts-primary" onClick={onPromote} disabled={saving || !isMeaningful(draft)}>{saving ? "Transformation…" : draft.promotedIdeaId ? "Ouvrir l’idée" : "Faire émerger le bon angle →"}</button></div></footer>
  </section></div>;
}

function CustomFieldEditor({ field, onChange, onRemove }: { field: DraftCustomField; onChange: (patch: Partial<DraftCustomField>) => void; onRemove: () => void }) {
  const value = field.value;
  return <div className="idea-draft-custom-field"><div className="idea-draft-custom-field-head"><input value={field.label} onChange={(event) => onChange({ label: event.target.value })} /><select value={field.type} onChange={(event) => { const type = event.target.value as DraftCustomFieldType; const reset: DraftCustomField["value"] = type === "checkbox" ? false : type === "tags" || type === "checklist" ? [] : ""; onChange({ type, value: reset, options: type === "select" ? ["Option 1", "Option 2"] : undefined }); }}>{Object.entries(FIELD_LABELS).map(([key, label]) => <option value={key} key={key}>{label}</option>)}</select><label className="idea-draft-show-field"><input type="checkbox" checked={field.showOnCard} onChange={(event) => onChange({ showOnCard: event.target.checked })} /> Carte</label><button type="button" onClick={onRemove} aria-label={`Supprimer le champ ${field.label}`}>×</button></div>{field.type === "checkbox" ? <label className="idea-draft-inline-check"><input type="checkbox" checked={value === true} onChange={(event) => onChange({ value: event.target.checked })} /> Activé</label> : field.type === "tags" ? <input value={Array.isArray(value) ? value.join(", ") : ""} onChange={(event) => onChange({ value: event.target.value.split(",").map((item) => item.trim()).filter(Boolean) })} placeholder="tag 1, tag 2" /> : field.type === "checklist" ? <ChecklistEditor value={Array.isArray(value) ? value as DraftChecklistItem[] : []} onChange={(next) => onChange({ value: next })} /> : field.type === "select" ? <><select value={String(value || "")} onChange={(event) => onChange({ value: event.target.value })}><option value="">Choisir…</option>{(field.options || []).map((option) => <option value={option} key={option}>{option}</option>)}</select><input value={(field.options || []).join(", ")} onChange={(event) => onChange({ options: event.target.value.split(",").map((item) => item.trim()).filter(Boolean) })} placeholder="Options séparées par des virgules" /></> : <input type={field.type === "date" ? "date" : field.type === "url" ? "url" : "text"} value={typeof value === "string" ? value : ""} onChange={(event) => onChange({ value: event.target.value })} placeholder={field.type === "url" ? "https://…" : "Valeur du champ"} />}</div>;
}

function ChecklistEditor({ value, onChange }: { value: DraftChecklistItem[]; onChange: (value: DraftChecklistItem[]) => void }) {
  return <div className="idea-draft-checklist">{value.map((item, index) => <label key={`${item.label}-${index}`}><input type="checkbox" checked={item.done} onChange={(event) => onChange(value.map((current, currentIndex) => currentIndex === index ? { ...current, done: event.target.checked } : current))} /><input value={item.label} onChange={(event) => onChange(value.map((current, currentIndex) => currentIndex === index ? { ...current, label: event.target.value } : current))} /><button type="button" onClick={() => onChange(value.filter((_current, currentIndex) => currentIndex !== index))}>×</button></label>)}<button type="button" onClick={() => onChange([...value, { label: "Nouvel élément", done: false }])}>+ Ajouter un élément</button></div>;
}
