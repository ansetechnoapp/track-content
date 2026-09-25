"use client";

import type { ProductionPlan } from "../domain/production-intent";

type ProductionPlanPreviewProps = {
  plan: ProductionPlan;
  onSelectScript?: (scriptId: string) => void;
};

export default function ProductionPlanPreview({ plan, onSelectScript }: ProductionPlanPreviewProps) {
  return (
    <section className="production-plan-preview" aria-label="Plan de production calculé">
      <header className="production-plan-heading">
        <div><span>PLAN DE PRODUCTION · V{plan.version}</span><h3>{plan.objective}</h3></div>
        <p>{plan.output.join(" · ")}</p>
      </header>

      {plan.missingInputs.length ? <div className="production-plan-missing" role="status">
        <strong>À préciser</strong>
        <ul>{plan.missingInputs.map((item) => <li key={item}>{item}</li>)}</ul>
      </div> : <p className="production-plan-ready">Les entrées du plan sont suffisamment définies pour préparer les étapes.</p>}

      <ol className="production-plan-steps">
        {plan.steps.map((step, index) => <li key={step.id} className={`is-${step.status}`}>
          <span className="production-plan-step-number">{String(index + 1).padStart(2, "0")}</span>
          <div><strong>{step.title}</strong><p>{step.detail}</p></div>
          <small>{step.status === "needs-input" ? "À préciser" : step.status === "script" ? "Script compatible" : step.owner === "capcut" ? "Manuel · CapCut" : "Manuel · projet"}</small>
        </li>)}
      </ol>

      <div className="production-plan-scripts">
        <strong>Scripts réellement disponibles pour ce parcours</strong>
        {plan.availableScripts.length ? <ul>{plan.availableScripts.map((script) => <li key={script.id}>
          <span><b>{script.name}</b><small>{script.detail}</small></span>
          <em>{script.role === "diagnostic" ? "Diagnostic uniquement" : "Plan uniquement"}</em>
          {onSelectScript ? <button type="button" onClick={() => onSelectScript(script.id)}>Afficher dans le catalogue</button> : null}
        </li>)}</ul> : <p>Aucun script compatible n’est enregistré actuellement. Les traitements ci-dessus restent manuels; le montage final se fait dans CapCut.</p>}
      </div>
      <p className="production-plan-human-gate">Aucune étape ne démarre automatiquement. Les boutons du catalogue agent restent des actions explicites et séparées.</p>
    </section>
  );
}
