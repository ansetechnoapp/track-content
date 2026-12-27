import type {
  ContentProductionProject,
  ProductionStageId,
} from "./content-production.ts";

export type ProjectOrigin = {
  ideaId: string;
  variantId: string;
  ideaRevision: number;
  title: string;
  angle: string;
  sourceIds: string[];
};
export type ProductionMedia = {
  id: string;
  kind: "clip" | "image" | "final";
  attemptId: string | null;
  fileName: string;
  mimeType: string;
  size: number;
  sha256: string;
  width: number;
  height: number;
  durationMs: number;
  createdAt: string;
};
export type GenerationAttempt = {
  id: string;
  sceneId: string;
  sourceAssetId: string;
  provider: string;
  sessionLabel: string;
  prompt: string;
  promptVersion: string;
  inputSnapshot: string;
  state: "prepared" | "started" | "imported" | "failed" | "abandoned";
  createdAt: string;
  updatedAt: string;
  note: string;
};
export type MediaReview = {
  id: string;
  mediaId: string;
  attemptId: string;
  decision: "accepted" | "rejected" | "retry";
  reason: string;
  reviewerId: string;
  createdAt: string;
  inputSnapshot: string;
  checks: {
    visual: boolean;
    motion: boolean;
    rights: boolean;
    watermark: boolean;
  };
};
export type ProductionLearning = {
  id: string;
  attemptId: string | null;
  observation: string;
  conclusion: string;
  nextAction: string;
  createdAt: string;
};
export type ProductionEvent = {
  id: string;
  type: string;
  detail: string;
  actor: string;
  createdAt: string;
  commandJson?: string;
};
export type ProductionPackage = {
  id: string;
  fileName: string;
  mediaIds: string[];
  createdAt: string;
  partial: boolean;
  inputSnapshot: string;
};
export type ProductionWorkflow = {
  attempts: GenerationAttempt[];
  media: ProductionMedia[];
  reviews: MediaReview[];
  selectedClips: Record<string, string>;
  learnings: ProductionLearning[];
  events: ProductionEvent[];
  packages: ProductionPackage[];
  finalMediaId: string | null;
  finalInputSnapshot: string | null;
};

export class ProductionError extends Error {
  status: number;
  constructor(message: string, status = 400) {
    super(message);
    this.name = "ProductionError";
    this.status = status;
  }
}
export const record = (value: unknown): value is Record<string, unknown> =>
  Boolean(value) && typeof value === "object" && !Array.isArray(value);
export function requiredText(
  value: unknown,
  label: string,
  max = 20000,
): string {
  if (typeof value !== "string" || !value.trim() || value.length > max)
    throw new ProductionError(`${label} invalide ou manquant.`);
  return value.trim();
}
export function safeId(value: unknown): string {
  const id = requiredText(value, "Identifiant", 150);
  if (!/^[a-zA-Z0-9][a-zA-Z0-9._-]*$/.test(id))
    throw new ProductionError("Identifiant invalide.");
  return id;
}
export function emptyWorkflow(): ProductionWorkflow {
  return {
    attempts: [],
    media: [],
    reviews: [],
    selectedClips: {},
    learnings: [],
    events: [],
    packages: [],
    finalMediaId: null,
    finalInputSnapshot: null,
  };
}

/** Old documents have no workflow. Corrupt modern documents must never silently lose history. */
export function parseWorkflow(value: unknown): ProductionWorkflow {
  if (value === undefined || value === null) return emptyWorkflow();
  if (!record(value))
    throw new ProductionError(
      "Le registre de production est illisible. Conserve sa sauvegarde.",
    );
  const result = emptyWorkflow();
  const keys = [
    "attempts",
    "media",
    "reviews",
    "learnings",
    "events",
    "packages",
  ] as const;
  for (const key of keys) {
    const items = value[key] ?? [];
    if (!Array.isArray(items) || items.length > 10000)
      throw new ProductionError(`Registre ${key} invalide.`);
    const ids = new Set<string>();
    for (const item of items) {
      if (!record(item)) throw new ProductionError(`Entrée ${key} invalide.`);
      safeId(item.id);
      if (ids.has(String(item.id)))
        throw new ProductionError(`Identifiant dupliqué dans ${key}.`);
      ids.add(String(item.id));
      requiredText(item.createdAt, "Date", 60);
      if (!Number.isFinite(Date.parse(String(item.createdAt))))
        throw new ProductionError("Date de production invalide.");
      if (key === "attempts") {
        for (const field of [
          "sceneId",
          "sourceAssetId",
          "provider",
          "prompt",
          "promptVersion",
          "inputSnapshot",
          "state",
        ])
          requiredText(item[field], field, 100000);
        if (
          !["prepared", "started", "imported", "failed", "abandoned"].includes(
            String(item.state),
          ) ||
          typeof item.note !== "string" ||
          typeof item.sessionLabel !== "string"
        )
          throw new ProductionError("Tentative invalide.");
      }
      if (key === "media") {
        if (
          !["clip", "image", "final"].includes(String(item.kind)) ||
          typeof item.fileName !== "string" ||
          typeof item.mimeType !== "string" ||
          !/^[a-f0-9]{64}$/.test(String(item.sha256))
        )
          throw new ProductionError("Média invalide.");
        for (const field of ["size", "width", "height", "durationMs"])
          if (
            typeof item[field] !== "number" ||
            !Number.isFinite(item[field]) ||
            Number(item[field]) < 0
          )
            throw new ProductionError("Mesure du média invalide.");
      }
      if (
        key === "reviews" &&
        (!["accepted", "rejected", "retry"].includes(String(item.decision)) ||
          !record(item.checks) ||
          typeof item.mediaId !== "string" ||
          typeof item.attemptId !== "string" ||
          typeof item.reason !== "string" ||
          typeof item.inputSnapshot !== "string")
      )
        throw new ProductionError("Validation invalide.");
      if (
        key === "learnings" &&
        ["observation", "conclusion", "nextAction"].some(
          (field) => typeof item[field] !== "string",
        )
      )
        throw new ProductionError("Retour d’expérience invalide.");
      if (
        key === "events" &&
        ["type", "detail", "actor"].some(
          (field) => typeof item[field] !== "string",
        )
      )
        throw new ProductionError("Événement invalide.");
      if (
        key === "packages" &&
        (!Array.isArray(item.mediaIds) ||
          typeof item.inputSnapshot !== "string" ||
          typeof item.fileName !== "string")
      )
        throw new ProductionError("Pack invalide.");
    }
    // Validation above preserves unknown optional fields for forward-compatible backups.
    (result[key] as unknown[]) = items;
  }
  if (
    value.selectedClips !== undefined &&
    (!record(value.selectedClips) ||
      Object.values(value.selectedClips).some((v) => typeof v !== "string"))
  )
    throw new ProductionError("Sélection de clips invalide.");
  result.selectedClips = record(value.selectedClips)
    ? (Object.fromEntries(
        Object.entries(value.selectedClips).filter(
          ([k]) => k !== "__proto__" && k !== "constructor",
        ),
      ) as Record<string, string>)
    : {};
  result.finalMediaId =
    typeof value.finalMediaId === "string" ? value.finalMediaId : null;
  result.finalInputSnapshot =
    typeof value.finalInputSnapshot === "string"
      ? value.finalInputSnapshot
      : null;
  return result;
}

export function parseOrigin(value: unknown): ProjectOrigin | null {
  if (!record(value)) return null;
  if (typeof value.ideaId !== "string" || typeof value.variantId !== "string")
    return null;
  return {
    ideaId: safeId(value.ideaId),
    variantId: safeId(value.variantId),
    ideaRevision: Number.isSafeInteger(value.ideaRevision)
      ? Number(value.ideaRevision)
      : 0,
    title: typeof value.title === "string" ? value.title : "",
    angle: typeof value.angle === "string" ? value.angle : "",
    sourceIds: Array.isArray(value.sourceIds)
      ? value.sourceIds.filter((v): v is string => typeof v === "string")
      : [],
  };
}

export function attemptSnapshot(
  project: ContentProductionProject,
  sceneId: string,
  sourceAssetId: string,
): string {
  const scene = project.scenes.find((s) => s.id === sceneId);
  const source = project.assets.find(
    (a) => a.id === sourceAssetId && a.sceneId === sceneId,
  );
  return JSON.stringify({
    scene: scene ?? null,
    source: source
      ? {
          id: source.id,
          src: source.src,
          prompt: source.prompt,
          version: source.version,
          referenceAssetId: source.referenceAssetId,
          generator: source.generator,
          promptType: source.promptType,
        }
      : null,
    script: project.script,
    format: project.format,
    style: project.style,
  });
}
export function attemptIsCurrent(
  project: ContentProductionProject,
  attempt: GenerationAttempt,
): boolean {
  return (
    attempt.inputSnapshot ===
    attemptSnapshot(project, attempt.sceneId, attempt.sourceAssetId)
  );
}
export function latestReview(
  project: ContentProductionProject,
  mediaId: string,
) {
  return [...project.workflow.reviews]
    .reverse()
    .find((r) => r.mediaId === mediaId);
}
export function acceptedClip(
  project: ContentProductionProject,
  sceneId: string,
): ProductionMedia | undefined {
  const id = project.workflow.selectedClips[sceneId];
  const media = project.workflow.media.find(
    (m) => m.id === id && m.kind === "clip",
  );
  const attempt = project.workflow.attempts.find(
    (a) => a.id === media?.attemptId && a.sceneId === sceneId,
  );
  const review = id ? latestReview(project, id) : undefined;
  return media &&
    attempt &&
    attemptIsCurrent(project, attempt) &&
    project.assets.find((a) => a.id === attempt.sourceAssetId)?.status ===
      "validée" &&
    review?.decision === "accepted" &&
    [
      review.checks.visual,
      review.checks.motion,
      review.checks.rights,
      review.checks.watermark,
    ].every((v) => v === true) &&
    review.inputSnapshot === attempt.inputSnapshot
    ? media
    : undefined;
}
export function productionProgress(project: ContentProductionProject) {
  const accepted = project.scenes.filter((s) =>
    acceptedClip(project, s.id),
  ).length;
  return {
    scenes: project.scenes.length,
    accepted,
    attempts: project.workflow.attempts.length,
    imported: project.workflow.media.filter((m) => m.kind === "clip").length,
    stale: project.workflow.attempts.filter(
      (a) => !attemptIsCurrent(project, a),
    ).length,
    readyForPack:
      project.scenes.length > 0 && accepted === project.scenes.length,
  };
}
export function packageSnapshot(project: ContentProductionProject) {
  return JSON.stringify(
    project.scenes
      .slice()
      .sort((a, b) => a.order - b.order)
      .map((s) => ({
        scene: s,
        mediaId: acceptedClip(project, s.id)?.id ?? null,
      })),
  );
}

export function finalSnapshot(project: ContentProductionProject) {
  return JSON.stringify({
    clips: packageSnapshot(project),
    voice: project.voiceNote,
    voiceChecks: project.voiceChecks,
    montage: project.capcutNote,
  });
}

export function stageReadiness(
  project: ContentProductionProject,
): Record<ProductionStageId, boolean> {
  const progress = productionProgress(project);
  const rights = Boolean(
    project.rightsNote.trim() &&
      project.referenceUrl.trim() &&
      !["unknown", "permission-pending"].includes(project.rights),
  );
  const prompts =
    project.scenes.length > 0 &&
    project.scenes.every((s) =>
      project.assets.some(
        (a) =>
          a.sceneId === s.id &&
          a.prompt.trim().length >= 80 &&
          a.version.trim(),
      ),
    );
  const images =
    project.scenes.length > 0 &&
    project.scenes.every((s) =>
      project.assets.some((a) => a.sceneId === s.id && a.status === "validée"),
    );
  const final =
    Boolean(
      project.workflow.media.find(
        (m) => m.id === project.workflow.finalMediaId && m.kind === "final",
      ),
    ) && project.workflow.finalInputSnapshot === finalSnapshot(project);
  return {
    idea: Boolean(project.title.trim()),
    niche: Boolean(project.niche.trim() && project.editorialLine.trim()),
    type: Boolean(project.contentType.trim() && project.format.trim()),
    rights,
    brief: Boolean(project.audience.trim() && project.promise.trim()),
    script: Boolean(
      project.script.trim() &&
        project.storyboardNote.trim() &&
        project.scenes.length &&
        project.scenes.every(
          (s) => s.title.trim() && s.visual.trim() && s.duration.trim(),
        ),
    ),
    prompts,
    images: images && rights && prompts,
    animation: images && rights && progress.readyForPack,
    voice:
      Boolean(project.voiceNote.trim()) &&
      Object.keys(project.voiceChecks).length >= 3 &&
      Object.values(project.voiceChecks).every(Boolean),
    capcut: final && progress.readyForPack && rights,
    quality:
      final &&
      progress.readyForPack &&
      rights &&
      Object.keys(project.qualityChecks).length >= 4 &&
      Object.values(project.qualityChecks).every(Boolean),
    publication:
      final &&
      project.stages.some((s) => s.id === "quality" && s.done) &&
      /^https:\/\//.test(project.publicationUrl) &&
      Boolean(project.publicationChannel.trim()),
  };
}

/** Revalidate dependent evidence without deleting any previous file or decision. */
export function reconcileProduction(
  project: ContentProductionProject,
  previous?: ContentProductionProject,
): ContentProductionProject {
  let next = project;
  if (
    previous &&
    (project.script !== previous.script ||
      JSON.stringify(project.assets) !== JSON.stringify(previous.assets) ||
      JSON.stringify(project.scenes) !== JSON.stringify(previous.scenes))
  ) {
    next = {
      ...next,
      stages: next.stages.map((s) =>
        [
          "prompts",
          "images",
          "animation",
          "capcut",
          "quality",
          "publication",
        ].includes(s.id)
          ? { ...s, done: false, humanValidated: false, status: "a-verifier" }
          : s,
      ),
    };
  }
  const ready = stageReadiness(next);
  return {
    ...next,
    stages: next.stages.map((s) =>
      s.done && !ready[s.id]
        ? { ...s, done: false, humanValidated: false, status: "a-verifier" }
        : s,
    ),
  };
}

export function applyProductionCommand(
  project: ContentProductionProject,
  input: unknown,
  actor: string,
  now: string,
  options: { allowMedia?: boolean; allowPackage?: boolean } = {},
): ContentProductionProject {
  if (!record(input)) throw new ProductionError("Action invalide.");
  const id = safeId(input.id);
  const type = requiredText(input.type, "Type d’action", 50);
  const previousEvent = project.workflow.events.find((e) => e.id === id);
  if (previousEvent) {
    if (previousEvent.commandJson !== JSON.stringify(input))
      throw new ProductionError(
        "Cette action a déjà été utilisée avec d’autres données.",
        409,
      );
    return project;
  }
  const next = structuredClone(project);
  const w = next.workflow;
  let detail = "";
  if (type === "prepare-attempt") {
    const sceneId = safeId(input.sceneId),
      sourceAssetId = safeId(input.sourceAssetId);
    const source = next.assets.find(
      (a) => a.id === sourceAssetId && a.sceneId === sceneId,
    );
    if (!source || !next.scenes.some((s) => s.id === sceneId))
      throw new ProductionError("Choisis une image de cette scène.");
    if (source.prompt.trim().length < 80)
      throw new ProductionError(
        "Rédige un prompt vidéo détaillé avant de préparer l’essai.",
      );
    const provider = requiredText(input.provider, "Fournisseur", 80);
    w.attempts.push({
      id,
      sceneId,
      sourceAssetId,
      provider,
      sessionLabel:
        typeof input.sessionLabel === "string"
          ? input.sessionLabel.slice(0, 100)
          : "",
      prompt: source.prompt,
      promptVersion: source.version,
      inputSnapshot: attemptSnapshot(next, sceneId, sourceAssetId),
      state: "prepared",
      createdAt: now,
      updatedAt: now,
      note: "",
    });
    detail = `Essai préparé · ${sceneId} · ${provider}`;
  } else if (type === "attempt-state") {
    const attempt = w.attempts.find((a) => a.id === input.attemptId);
    if (!attempt) throw new ProductionError("Essai introuvable.", 404);
    if (!["started", "failed", "abandoned"].includes(String(input.state)))
      throw new ProductionError("Transition invalide.");
    if (attempt.state === "imported")
      throw new ProductionError(
        "Un essai importé se traite depuis sa validation.",
      );
    if (
      input.state === "started" &&
      (!attemptIsCurrent(next, attempt) || attempt.state !== "prepared")
    )
      throw new ProductionError(
        "Cet essai doit être préparé avec les entrées actuelles.",
      );
    attempt.state = input.state as GenerationAttempt["state"];
    attempt.updatedAt = now;
    attempt.note =
      typeof input.note === "string" ? input.note.slice(0, 2000) : "";
    detail = `État déclaré manuellement · ${attempt.sceneId} · ${attempt.state}`;
  } else if (type === "attach-media") {
    if (!options.allowMedia || !record(input.media))
      throw new ProductionError(
        "Utilise l’import de fichier pour enregistrer un média.",
        403,
      );
    const media = input.media as unknown as ProductionMedia;
    parseWorkflow({ ...emptyWorkflow(), media: [media] });
    if (w.media.some((m) => m.id === media.id)) return project;
    if (media.kind === "clip") {
      const attempt = w.attempts.find((a) => a.id === media.attemptId);
      if (!attempt)
        throw new ProductionError(
          "Le média ne correspond pas à un essai de ce projet.",
        );
      attempt.state = "imported";
      attempt.updatedAt = now;
    } else if (media.kind === "image") {
      const sceneId = safeId(input.sceneId);
      if (!next.scenes.some((s) => s.id === sceneId))
        throw new ProductionError("Scène introuvable.");
      next.assets.push({
        id: media.id,
        fileName: media.fileName,
        sceneId,
        generator: "Import manuel · provenance à documenter",
        promptType: "image-vers-vidéo",
        referenceAssetId: "",
        prompt: "",
        version: "v1",
        status: "à documenter",
        src: `/api/content-production/projects/${encodeURIComponent(next.projectId)}/media/${media.id}`,
      });
    } else {
      w.finalMediaId = media.id;
      w.finalInputSnapshot = finalSnapshot(next);
    }
    w.media.push(media);
    detail = `Média importé et contrôlé · ${media.fileName}`;
  } else if (type === "review-media") {
    const media = w.media.find(
      (m) => m.id === input.mediaId && m.kind === "clip",
    );
    const attempt = w.attempts.find((a) => a.id === media?.attemptId);
    if (!media || !attempt)
      throw new ProductionError("Importe un clip réel avant de le valider.");
    if (!["accepted", "rejected", "retry"].includes(String(input.decision)))
      throw new ProductionError("Décision invalide.");
    const reason = requiredText(
      input.reason,
      "Observation de validation",
      4000,
    );
    const checks = {
      visual: record(input.checks) && input.checks.visual === true,
      motion: record(input.checks) && input.checks.motion === true,
      rights: record(input.checks) && input.checks.rights === true,
      watermark: record(input.checks) && input.checks.watermark === true,
    };
    if (
      input.decision === "accepted" &&
      (!attemptIsCurrent(next, attempt) ||
        !Object.values(checks).every(Boolean) ||
        !stageReadiness(next).rights ||
        next.assets.find((a) => a.id === attempt.sourceAssetId)?.status !==
          "validée")
    )
      throw new ProductionError(
        "Vérifie les quatre critères, les droits du projet et l’image source ; utilise un essai à jour avant de l’accepter.",
      );
    w.reviews.push({
      id,
      mediaId: media.id,
      attemptId: attempt.id,
      decision: input.decision as MediaReview["decision"],
      reason,
      checks,
      reviewerId: actor,
      createdAt: now,
      inputSnapshot: attempt.inputSnapshot,
    });
    if (input.decision === "accepted")
      w.selectedClips[attempt.sceneId] = media.id;
    else if (w.selectedClips[attempt.sceneId] === media.id)
      delete w.selectedClips[attempt.sceneId];
    detail = `Décision humaine · ${media.fileName} · ${input.decision}`;
  } else if (type === "learning") {
    const attemptId =
      typeof input.attemptId === "string" && input.attemptId
        ? input.attemptId
        : null;
    if (attemptId && !w.attempts.some((a) => a.id === attemptId))
      throw new ProductionError("Essai inconnu.");
    w.learnings.push({
      id,
      attemptId,
      observation: requiredText(input.observation, "Observation", 4000),
      conclusion:
        typeof input.conclusion === "string"
          ? input.conclusion.slice(0, 4000)
          : "",
      nextAction:
        typeof input.nextAction === "string"
          ? input.nextAction.slice(0, 4000)
          : "",
      createdAt: now,
    });
    detail = "Retour d’expérience enregistré et relié à l’idée d’origine";
  } else if (type === "record-package") {
    if (!options.allowPackage || !record(input.package))
      throw new ProductionError("Utilise l’export vérifié.", 403);
    w.packages.push(input.package as unknown as ProductionPackage);
    detail = "Pack CapCut créé avec les fichiers vérifiés";
  } else throw new ProductionError("Action inconnue.");
  w.events.push({
    id,
    type,
    detail,
    actor,
    createdAt: now,
    commandJson: JSON.stringify(input),
  });
  return reconcileProduction(next);
}
