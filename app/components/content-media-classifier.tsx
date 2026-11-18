"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  capcutReportToMediaRecords,
  computeProjectClassification,
  deriveContentMedia,
  MEDIA_ORIGIN_LABELS,
  MEDIA_TREATMENT_LABELS,
  MEDIA_TREATMENTS,
  mediaOriginSummary,
  makeMediaOriginSegment,
  mergeToolMediaCatalog,
  mergeCapcutMedia,
  type AiSourceDetail,
  type ContentMediaRecord,
  type ExistingSourceDetail,
  type MediaClassification,
  type MediaOriginSummary,
  type MediaOriginSegment,
  type MediaSurface,
  type MediaTreatment,
  type MediaTreatmentStep,
} from "../domain/content-media";
import { readableErrorMessage } from "../domain/errors";
import {
  unionWorkflowRequirements,
  WORKFLOW_RULES_VERSION,
} from "../domain/production-workflow-rules";
import { PRODUCTION_STAGE_DEFINITIONS } from "../domain/content-production";
import { failureMessage } from "../features/production/failure-message";
import { useAppDispatch } from "../store/hooks";
import { flushWorkspaceDocument } from "../store/workspace-thunks";
import {
  useLazyCapcutDraftInspectionProjectQuery,
  useToolsArtifactsQuery,
} from "../store/api";
import ToolsQueryError from "./tools-query-error";

type Props = {
  projectId: string;
  projectTitle: string;
  linkedDraftId: string;
  media: ContentMediaRecord[];
  onMediaChanged: (media: ContentMediaRecord[]) => Promise<void>;
};

const EXISTING_DETAILS: ExistingSourceDetail[] = ["brut", "reposte", "compilation", "spiral-hypnose", "histoire"];
const AI_DETAILS: AiSourceDetail[] = ["trouvee-ailleurs", "creee-par-toi"];
const SURFACES: MediaSurface[] = ["asset", "workflow", "tool", "capcut"];

const DETAIL_LABELS: Record<ExistingSourceDetail | AiSourceDetail, string> = {
  brut: "Brut",
  reposte: "Reposté",
  compilation: "Compilation",
  "spiral-hypnose": "Spiral / hypnose",
  histoire: "Histoire",
  "trouvee-ailleurs": "Trouvée ailleurs",
  "creee-par-toi": "Créée par toi",
};

const STAGE_LABELS = Object.fromEntries(
  PRODUCTION_STAGE_DEFINITIONS.map((stage) => [stage.id, stage.shortLabel]),
) as Record<string, string>;

function StageBadge({ visible, label }: { visible: boolean; label: string }) {
  return (
    <span className={visible ? "media-stage-badge is-on" : "media-stage-badge"}>
      {label}
    </span>
  );
}

export default function ContentMediaClassifier({ projectId, projectTitle, linkedDraftId, media, onMediaChanged }: Props) {
  const dispatch = useAppDispatch();
  const [workingMedia, setWorkingMedia] = useState(media);
  const [hasUnsavedMedia, setHasUnsavedMedia] = useState(false);
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const [importing, setImporting] = useState(false);
  const [openMediaId, setOpenMediaId] = useState("");
  const [originFilter, setOriginFilter] = useState<MediaOriginSummary | "all">("all");
  const [classificationFilter, setClassificationFilter] = useState<MediaClassification | "all">("all");
  const [detailFilter, setDetailFilter] = useState<ExistingSourceDetail | AiSourceDetail | "all">("all");
  const [surfaceFilter, setSurfaceFilter] = useState<MediaSurface | "all">("all");
  const [treatmentFilter, setTreatmentFilter] = useState<MediaTreatment | "all">("all");
  const [loadCapcutDraftInspection] = useLazyCapcutDraftInspectionProjectQuery();
  const {
    currentData: toolArtifacts,
    error: toolArtifactsError,
    isError: toolArtifactsIsError,
    isFetching: toolArtifactsFetching,
    refetch: refetchToolArtifacts,
  } = useToolsArtifactsQuery({ projectId }, { skip: !projectId });
  const persistQueue = useRef(Promise.resolve());
  const persistGeneration = useRef(0);
  const persist = useCallback(async (nextMedia: ContentMediaRecord[]): Promise<boolean> => {
    const generation = ++persistGeneration.current;
    setWorkingMedia(nextMedia);
    setHasUnsavedMedia(true);
    setNotice("");
    setError("");
    const write = persistQueue.current.then(() => onMediaChanged(nextMedia));
    persistQueue.current = write.then(() => undefined, () => undefined);
    try {
      await write;
      if (generation === persistGeneration.current) {
        setHasUnsavedMedia(false);
        setNotice("Catalogue des médias enregistré sur cet appareil.");
      }
      return true;
    } catch (cause) {
      if (generation === persistGeneration.current) {
        setHasUnsavedMedia(true);
        setError(failureMessage(cause, "L'enregistrement local du catalogue a échoué."));
        setNotice("Tes modifications restent affichées dans ce module. Réessaie de les enregistrer avant de quitter.");
      }
      return false;
    }
  }, [onMediaChanged]);

  const visibleMedia = hasUnsavedMedia ? workingMedia : media;

  const summary = useMemo(() => computeProjectClassification(visibleMedia), [visibleMedia]);
  const treatments = useMemo(
    () => [...new Set(visibleMedia.flatMap((item) => item.treatments.map((step) => step.treatment)))],
    [visibleMedia],
  );
  const classifiedCount = visibleMedia.filter((item) => item.classification === "classified").length;
  const allMediaClassified = visibleMedia.length > 0 && classifiedCount === visibleMedia.length;
  const workflow = useMemo(() => unionWorkflowRequirements(treatments, allMediaClassified), [treatments, allMediaClassified]);
  const filteredMedia = useMemo(() => visibleMedia.filter((item) => {
    if (originFilter !== "all" && mediaOriginSummary(item) !== originFilter) return false;
    if (classificationFilter !== "all" && item.classification !== classificationFilter) return false;
    if (detailFilter !== "all" && !item.segments.some((segment) => segment.detail === detailFilter)) return false;
    if (surfaceFilter !== "all" && item.surface !== surfaceFilter) return false;
    if (treatmentFilter !== "all" && !item.treatments.some((step) => step.treatment === treatmentFilter)) return false;
    return true;
  }), [classificationFilter, detailFilter, originFilter, surfaceFilter, treatmentFilter, visibleMedia]);

  useEffect(() => {
    if (toolArtifactsFetching || toolArtifacts === undefined) return;
    const nextMedia = mergeToolMediaCatalog(visibleMedia, undefined, projectId, new Date().toISOString(), toolArtifacts);
    const changed = nextMedia.length !== visibleMedia.length
      || nextMedia.some((item, index) => {
        const previous = visibleMedia[index];
        return !previous
          || previous.mediaId !== item.mediaId
          || previous.sourceRef !== item.sourceRef
          || previous.label !== item.label
          || previous.kind !== item.kind;
      });
    if (!changed) return;
    let active = true;
    queueMicrotask(() => {
      if (active) void persist(nextMedia);
    });
    return () => { active = false; };
  }, [persist, projectId, toolArtifacts, toolArtifactsFetching, visibleMedia]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(""), 6000);
    return () => window.clearTimeout(timer);
  }, [notice]);

  async function importCapcutMedia() {
    if (!linkedDraftId || !projectId) return;
    setImporting(true);
    try {
      const report = await loadCapcutDraftInspection({ projectId, draftId: linkedDraftId }).unwrap();
      if (!report || typeof report !== "object") throw new Error("Le projet CapCut lié est illisible pour l'inventaire média.");
      const visible = capcutReportToMediaRecords(report, new Date().toISOString());
      if (!visible.length) throw new Error("Aucun média visible dans le projet CapCut lié.");
      await persist(mergeCapcutMedia(visibleMedia, visible));
    } catch (cause) {
      setError(failureMessage(cause, "L'import des médias CapCut a échoué."));
    } finally {
      setImporting(false);
    }
  }

  function updateMedia(mediaId: string, update: (media: ContentMediaRecord) => ContentMediaRecord) {
    void persist(visibleMedia.map((item) => (item.mediaId === mediaId ? update(item) : item)));
  }

  function addSegment(media: ContentMediaRecord, kind: "source-existante" | "source-ia", detail: ExistingSourceDetail | AiSourceDetail) {
    const now = new Date().toISOString();
    const segment: MediaOriginSegment = makeMediaOriginSegment({ kind, detail }, now);
    const segments = [...media.segments, segment];
    updateMedia(media.mediaId, (item) => ({ ...item, segments, classification: "classified", updatedAt: now }));
  }

  function removeSegment(media: ContentMediaRecord, segmentId: string) {
    const segments = media.segments.filter((segment) => segment.id !== segmentId);
    updateMedia(media.mediaId, (item) => ({ ...item, segments, classification: segments.length ? "classified" : "unclassified", updatedAt: new Date().toISOString() }));
  }

  function addTreatment(media: ContentMediaRecord, treatment: MediaTreatment) {
    const step: MediaTreatmentStep = { id: `traitement-${crypto.randomUUID().slice(0, 8)}`, treatment, note: "", addedAt: new Date().toISOString() };
    updateMedia(media.mediaId, (item) => ({ ...item, treatments: [...item.treatments, step], updatedAt: new Date().toISOString() }));
  }

  function moveTreatment(media: ContentMediaRecord, index: number, direction: -1 | 1) {
    const next = [...media.treatments];
    const target = index + direction;
    if (target < 0 || target >= next.length) return;
    [next[index], next[target]] = [next[target], next[index]];
    updateMedia(media.mediaId, (item) => ({ ...item, treatments: next, updatedAt: new Date().toISOString() }));
  }

  function removeTreatment(media: ContentMediaRecord, stepId: string) {
    updateMedia(media.mediaId, (item) => ({ ...item, treatments: item.treatments.filter((step) => step.id !== stepId), updatedAt: new Date().toISOString() }));
  }

  function deriveFrom(parentMedia: ContentMediaRecord, treatment: MediaTreatment) {
    const now = new Date().toISOString();
    const derived = deriveContentMedia(
      parentMedia,
      {
        mediaId: `media-${crypto.randomUUID().slice(0, 8)}`,
        sourceRef: `${parentMedia.sourceRef}#${treatment}`,
        label: `${parentMedia.label} · ${MEDIA_TREATMENT_LABELS[treatment]}`,
        surface: "tool",
        treatment,
      },
      now,
    );
    void persist([...visibleMedia, derived]);
    setOpenMediaId(derived.mediaId);
  }

  async function saveNow() {
    try {
      if (hasUnsavedMedia && !await persist(visibleMedia)) return;
      await dispatch(flushWorkspaceDocument({ kind: "project", id: projectId })).unwrap();
      setNotice("Catalogue enregistré dans D1.");
    } catch (cause) {
      setError(failureMessage(cause, "La sauvegarde D1 a échoué."));
    }
  }

  return (
    <section className="media-classifier" aria-label="Classification des médias">
      <header className="media-classifier-header">
        <div>
          <span className="studio-eyebrow">CAPCUT · CLASSIFICATION V4 · LOCAL · 0 €</span>
          <h2>{projectTitle ? `Médias · ${projectTitle}` : "Catalogue des médias du projet"}</h2>
          <p>
            Chaque média porte ses segments d&apos;origine et son pipeline de traitements.
            La classification du projet est calculée automatiquement : aucune origine globale manuelle.
            L&apos;inspection lit le brouillon CapCut lié au projet pour en lister les médias visibles.
          </p>
        </div>
        <div className="media-classifier-actions">
          <button type="button" className="tools-dashboard-quiet-button" onClick={() => void importCapcutMedia()} disabled={!linkedDraftId || importing}>
            {importing ? "Lecture du brouillon…" : "Importer les médias CapCut visibles"}
          </button>
          <button type="button" className="studio-project-primary-button" onClick={() => void saveNow()} disabled={hasUnsavedMedia && !error}>
            {hasUnsavedMedia ? "Réessayer puis enregistrer dans D1" : "Enregistrer dans D1"}
          </button>
        </div>
      </header>

      {toolArtifactsFetching && !toolArtifacts ? <p className="workspace-hint" role="status">Lecture des résultats des outils pour ce projet…</p> : null}
      {toolArtifactsIsError ? <ToolsQueryError
        title={toolArtifacts ? "Actualisation des résultats impossible" : "Import automatique des résultats indisponible"}
        message={toolArtifacts
          ? `Les derniers résultats chargés pour ce projet restent conservés. ${readableErrorMessage(toolArtifactsError, "Le registre local n’a pas répondu.")}`
          : `Les médias déjà présents restent consultables, mais les résultats récents des outils n’ont pas été importés. ${readableErrorMessage(toolArtifactsError, "Le registre local n’a pas répondu.")}`}
        isRetrying={toolArtifactsFetching}
        onRetry={() => void refetchToolArtifacts()}
      /> : null}

      <div className="media-classifier-summary">
        <div className="media-classifier-origin">
          <span>CLASSIFICATION CALCULÉE DU PROJET</span>
          <strong>{MEDIA_ORIGIN_LABELS[summary.classification]}</strong>
          <small>
            {summary.mediaCount} média(s) · {summary.classifiedCount} classé(s) · {summary.unclassifiedCount} à classer
            {summary.hybridCount ? ` · ${summary.hybridCount} hybride(s)` : ""}
          </small>
        </div>
        <div className="media-classifier-workflow">
          <span>ÉTAPES RÉELLEMENT NÉCESSAIRES · RÈGLES V{WORKFLOW_RULES_VERSION}</span>
          <div className="media-stage-list">
            <StageBadge visible={workflow.stages.script} label={STAGE_LABELS.script || "Écriture"} />
            <StageBadge visible={workflow.stages.prompts} label={STAGE_LABELS.prompts || "Prompts"} />
            <StageBadge visible={workflow.stages.images} label={STAGE_LABELS.images || "Images"} />
            <StageBadge visible={workflow.stages.animation} label={STAGE_LABELS.animation || "Vidéo IA"} />
            <StageBadge visible={workflow.stages.voice} label={STAGE_LABELS.voice || "Voix"} />
            <StageBadge visible={workflow.stages.capcut} label={STAGE_LABELS.capcut || "CapCut"} />
            <StageBadge visible={workflow.stages.quality} label={STAGE_LABELS.quality || "Qualité"} />
            <StageBadge visible={workflow.stages.publication} label={STAGE_LABELS.publication || "Publier"} />
          </div>
          <small>
            {workflow.voice === "required"
              ? "Voix requise pour ce projet."
              : workflow.voice === "optional"
                ? "Voix optionnelle selon les traitements."
                : "Voix non nécessaire."}
          </small>
        </div>
      </div>

      <div className="media-classifier-filters" aria-label="Filtres du catalogue média">
        <label>Origine
          <select value={originFilter} onChange={(event) => setOriginFilter(event.target.value as MediaOriginSummary | "all")}>
            <option value="all">Toutes</option>
            {Object.entries(MEDIA_ORIGIN_LABELS).map(([value, label]) => <option key={value} value={value}>{label}</option>)}
          </select>
        </label>
        <label>Classement
          <select value={classificationFilter} onChange={(event) => setClassificationFilter(event.target.value as MediaClassification | "all")}>
            <option value="all">Tous</option>
            <option value="classified">Classés</option>
            <option value="unclassified">À classer</option>
          </select>
        </label>
        <label>Détail d&apos;origine
          <select value={detailFilter} onChange={(event) => setDetailFilter(event.target.value as ExistingSourceDetail | AiSourceDetail | "all")}>
            <option value="all">Tous</option>
            {[...EXISTING_DETAILS, ...AI_DETAILS].map((value) => <option key={value} value={value}>{DETAIL_LABELS[value]}</option>)}
          </select>
        </label>
        <label>Surface
          <select value={surfaceFilter} onChange={(event) => setSurfaceFilter(event.target.value as MediaSurface | "all")}>
            <option value="all">Toutes</option>
            {SURFACES.map((value) => <option key={value} value={value}>{value}</option>)}
          </select>
        </label>
        <label>Traitement
          <select value={treatmentFilter} onChange={(event) => setTreatmentFilter(event.target.value as MediaTreatment | "all")}>
            <option value="all">Tous</option>
            {MEDIA_TREATMENTS.map((value) => <option key={value} value={value}>{MEDIA_TREATMENT_LABELS[value]}</option>)}
          </select>
        </label>
      </div>

      {error ? <p className="classifier-message is-error" role="alert">{error}</p> : null}
      {notice ? <p className="classifier-message" role="status">{notice}</p> : null}

      {filteredMedia.length ? (
        <div className="media-classifier-list">
          {filteredMedia.map((item) => {
            const origin = mediaOriginSummary(item);
            const open = openMediaId === item.mediaId;
            return (
              <article className="media-record" key={item.mediaId}>
                <button type="button" className="media-record-summary" onClick={() => setOpenMediaId(open ? "" : item.mediaId)} aria-expanded={open}>
                  <span className="media-record-name">{item.label}</span>
                  <span className={`media-origin-badge is-${origin}`}>{MEDIA_ORIGIN_LABELS[origin]}</span>
                  <small>{item.surface} · {item.treatments.length} traitement(s) · {item.segments.length} segment(s)</small>
                </button>
                {open ? (
                  <div className="media-record-editor">
                    <div className="media-record-block">
                      <span>SEGMENTS D&apos;ORIGINE</span>
                      <div className="media-segment-list">
                        {item.segments.map((segment) => (
                          <span className="media-segment" key={segment.id}>
                            {segment.kind === "source-ia" ? "IA" : "Existant"} · {DETAIL_LABELS[segment.detail]}
                            <button type="button" onClick={() => removeSegment(item, segment.id)} aria-label={`Retirer le segment ${DETAIL_LABELS[segment.detail]}`}>×</button>
                          </span>
                        ))}
                        {!item.segments.length ? <small>Aucun segment : média à classer.</small> : null}
                      </div>
                      <div className="media-segment-actions">
                        {EXISTING_DETAILS.map((detail) => (
                          <button key={detail} type="button" onClick={() => addSegment(item, "source-existante", detail)}>+ {DETAIL_LABELS[detail]}</button>
                        ))}
                        {AI_DETAILS.map((detail) => (
                          <button key={detail} type="button" onClick={() => addSegment(item, "source-ia", detail)}>+ IA {DETAIL_LABELS[detail]}</button>
                        ))}
                      </div>
                      {item.segments.length > 1 ? <small>{origin === "hybrid"
                        ? "Ce média combine une source réutilisée et un élément créé pour ce projet."
                        : origin === "reused"
                          ? "Plusieurs segments sont déclarés, mais aucun élément créé ici : origine réutilisée."
                          : "Plusieurs segments créés pour ce projet : origine originale."}</small> : null}
                    </div>
                    <div className="media-record-block">
                      <span>PIPELINE DE TRAITEMENTS (ORDONNÉ)</span>
                      <ol className="media-treatment-list">
                        {item.treatments.map((step, index) => (
                          <li key={step.id}>
                            <strong>{index + 1}. {MEDIA_TREATMENT_LABELS[step.treatment]}</strong>
                            <span className="media-treatment-controls">
                              <button type="button" onClick={() => moveTreatment(item, index, -1)} disabled={index === 0} aria-label="Monter">↑</button>
                              <button type="button" onClick={() => moveTreatment(item, index, 1)} disabled={index === item.treatments.length - 1} aria-label="Descendre">↓</button>
                              <button type="button" onClick={() => removeTreatment(item, step.id)} aria-label={`Retirer ${MEDIA_TREATMENT_LABELS[step.treatment]}`}>×</button>
                            </span>
                          </li>
                        ))}
                        {!item.treatments.length ? <small>Aucun traitement déclaré.</small> : null}
                      </ol>
                      <div className="media-segment-actions">
                        {MEDIA_TREATMENTS.map((treatment) => (
                          <button key={treatment} type="button" onClick={() => addTreatment(item, treatment)}>+ {MEDIA_TREATMENT_LABELS[treatment]}</button>
                        ))}
                      </div>
                    </div>
                    <div className="media-record-block">
                      <span>DÉRIVÉ (HÉRITE DE L&apos;ORIGINE DU PARENT)</span>
                      <div className="media-segment-actions">
                        {(["montage-improvement", "derivative-generation", "satisfying-loop"] as MediaTreatment[]).map((treatment) => (
                          <button key={treatment} type="button" onClick={() => deriveFrom(item, treatment)}>Créer dérivé · {MEDIA_TREATMENT_LABELS[treatment]}</button>
                        ))}
                      </div>
                    </div>
                  </div>
                ) : null}
              </article>
            );
          })}
        </div>
      ) : (
        <div className="media-classifier-empty">
          <strong>{media.length ? "Aucun média ne correspond aux filtres." : "Aucun média dans le catalogue."}</strong>
          <span>{media.length ? "Modifie les filtres pour afficher d’autres médias." : "Importe les médias CapCut visibles du brouillon lié pour commencer la classification."}</span>
        </div>
      )}
    </section>
  );
}
