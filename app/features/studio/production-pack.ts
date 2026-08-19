import type { StudioPlan } from "../../domain/studio";

export function studioPlanToManifest(plan: StudioPlan): string {
  return JSON.stringify({
    format: "track-content-studio-manifest",
    version: 1,
    projectId: plan.projectId,
    status: plan.status,
    createdAt: plan.createdAt,
    rights: {
      status: plan.rightsStatus,
      note: plan.rightsNote,
      blockingReasons: plan.blockingReasons,
    },
    source: plan.source,
    brief: plan.brief,
    strategy: plan.strategy,
    script: plan.script,
    storyboard: plan.storyboard,
    assetChecklist: plan.assetChecklist,
    checks: plan.checks,
    nextActions: plan.nextActions,
    sourcePolicy: plan.sourcePolicy,
  }, null, 2);
}

export function studioPlanToMarkdown(plan: StudioPlan): string {
  const status = plan.status === "blocked" ? "BLOQUÉ — droits à confirmer" : "PRÊT POUR RELECTURE";
  const steps = plan.strategy.steps
    .map((step, index) => `${index + 1}. **${step.label}** — ${step.action}\n   - Sortie : ${step.output}\n   - Garde : ${step.gate}`)
    .join("\n");
  const storyboard = plan.storyboard
    .map((scene) => `| ${scene.timecode} | ${scene.purpose} | ${scene.visual} | ${scene.narration} |`)
    .join("\n");
  const checks = plan.checks
    .map((check) => `- [ ] ${check.label} — ${check.detail}`)
    .join("\n");
  const assets = plan.assetChecklist.map((item) => `- [ ] ${item}`).join("\n");
  const nextActions = plan.nextActions.map((item) => `- ${item}`).join("\n");

  return `# Pack de production — ${plan.projectId}

> Statut : **${status}**  
> Créé le : ${plan.createdAt}

## Source étudiée

- Titre : ${plan.source.title}
- URL : ${plan.source.url}
- Chaîne : ${plan.source.channelName || "inconnue"}
- Publication : ${plan.source.publishedAt || "inconnue"}
- Durée : ${plan.source.durationSeconds === null ? "inconnue" : `${plan.source.durationSeconds} secondes`}
- Captions : ${plan.source.captionsAvailable ? "disponibles" : "non disponibles"}

## Droits et provenance

- Statut déclaré : **${plan.rightsStatus}**
- Note ou preuve : ${plan.rightsNote || "Aucune preuve enregistrée."}
${plan.blockingReasons.length ? `\n### Blocages\n\n${plan.blockingReasons.map((reason) => `- ${reason}`).join("\n")}` : ""}

## Brief original

- Niche : ${plan.brief.niche}
- Public : ${plan.brief.audience}
- Angle : ${plan.brief.originalAngle}
- Promesse : ${plan.brief.promise}
- Différenciation : ${plan.brief.differentiator}

## Stratégie : ${plan.strategy.methodName}

${plan.strategy.objective}

Cadence proposée : ${plan.strategy.cadence}

Piliers : ${plan.strategy.pillars.join(" · ")}

### Étapes

${steps}

### Règles non négociables

${plan.strategy.nonNegotiables.map((rule) => `- ${rule}`).join("\n")}

## Script de travail

${plan.script}

## Storyboard vertical 9:16

| Timecode | Fonction | Visuel | Narration |
| --- | --- | --- | --- |
${storyboard}

## Assets à préparer

${assets}

## Contrôle avant export

${checks}

## Prochaines actions

${nextActions}

## Politique de transformation

${plan.sourcePolicy}
`;
}
