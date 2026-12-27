"use client";

import { useState } from "react";
import { formatCompact, formatDate } from "../features/tracking/formatters";
import {
  getNicheById,
  getReferencesForNiche,
  nicheCandidates,
  type ConfusionRisk,
} from "../features/niches/niche-analysis";
import type { ReferenceComparison, ReferenceComparisonRow } from "../features/niches/niche-api";
import type { TrackedChannel } from "../lib/tracked-channels";
import { useNichesCatalogQuery, useReferenceComparisonMutation } from "../store/api";
import { NicheToChannelsBar } from "./channel-niche-linker";

const riskLabel: Record<ConfusionRisk, string> = {
  faible: "Cohabitation naturelle",
  modéré: "À cadrer",
  élevé: "À séparer",
};

export default function NicheLab({ trackedChannels = [] }: { trackedChannels?: TrackedChannel[] }) {
  const [selectedId, setSelectedId] = useState(nicheCandidates[0].id);
  const { data: catalog } = useNichesCatalogQuery();
  const [compareReferences, comparisonState] = useReferenceComparisonMutation();
  const comparison = comparisonState.data;
  const comparisonLoading = comparisonState.isLoading;
  const [comparisonError, setComparisonError] = useState<string | null>(null);
  const builtinIds = new Set(nicheCandidates.map((item) => item.id));
  const customNiches = (catalog?.niches || []).filter((item) => !builtinIds.has(item.id));
  const selectedCustom = customNiches.find((item) => item.id === selectedId) || null;
  const selected = getNicheById(selectedId);
  const references = selectedCustom ? [] : getReferencesForNiche(selected);

  function selectNiche(id: string) {
    setSelectedId(id);
    comparisonState.reset();
    setComparisonError(null);
  }

  async function analyzeReferences() {
    setComparisonError(null);
    try {
      await compareReferences(selected.references).unwrap();
    } catch (error) {
      setComparisonError(error instanceof Error ? error.message : "La comparaison a échoué.");
    }
  }

  return (
    <section className="niche-lab" aria-labelledby="niche-lab-title">
      <div className="niche-lab-heading">
        <div>
          <p className="eyebrow">DOSSIER DE POSITIONNEMENT · 02</p>
          <h2 id="niche-lab-title">Chercher une niche, <em>sans perdre la ligne.</em></h2>
          <p className="niche-lab-lede">
            Les références servent à formuler des hypothèses. Le score mesure la cohérence entre des sujets pour une même chaîne,
            pas leur popularité ni une garantie de réussite.
          </p>
        </div>
        <div className="niche-lab-rule">
          <span>RÈGLE DE TEST</span>
          <strong>70 % cœur · 20 % adjacent · 10 % expérimentation</strong>
        </div>
      </div>

      <div className="niche-summary-grid" aria-label="Résumé de l’analyse">
        <NicheSummary value={`${nicheCandidates.length + customNiches.length}`} label="pistes éditoriales" detail={customNiches.length ? `dont ${customNiches.length} personnalisée${customNiches.length > 1 ? "s" : ""}` : "à confirmer par les publications"} tone="lime" />
        <NicheSummary value="3" label="compatibilités fortes" detail="score de cohérence ≥ 75" tone="blue" />
        <NicheSummary value="0 €" label="coût de la veille" detail="références publiques et stockage local" tone="peach" />
      </div>

      <div className="niche-lab-grid">
        <div className="niche-candidate-list">
          <div className="subsection-heading"><h3>Pistes détectées</h3><span>sélectionner une promesse</span></div>
          {nicheCandidates.map((niche) => (
            <button
              className={`niche-candidate ${niche.id === selectedId ? "selected" : ""}`}
              key={niche.id}
              type="button"
              onClick={() => selectNiche(niche.id)}
              aria-pressed={niche.id === selectedId}
            >
              <span className="niche-candidate-top"><strong>{niche.label}</strong><span>{niche.editorialFit}/100</span></span>
              <span className="niche-candidate-description">{niche.description}</span>
              <span className="niche-progress"><span style={{ width: `${niche.editorialFit}%` }} /></span>
              <span className="niche-candidate-meta"><span>{niche.pillars.slice(0, 2).join(" · ")}</span><span>{niche.evidence}</span></span>
            </button>
          ))}
          {customNiches.length ? (
            <>
              <div className="subsection-heading"><h3>Niches personnalisées & Desktop</h3><span>{customNiches.length} ajoutée{customNiches.length > 1 ? "s" : ""}</span></div>
              {customNiches.map((niche) => (
                <button
                  className={`niche-candidate ${niche.id === selectedId ? "selected" : ""}`}
                  key={niche.id}
                  type="button"
                  onClick={() => selectNiche(niche.id)}
                  aria-pressed={niche.id === selectedId}
                >
                  <span className="niche-candidate-top"><strong>{niche.label}</strong><span>{niche.editorialFit}/100</span></span>
                  <span className="niche-candidate-description">{niche.description || "Niche personnalisée prête à être reliée."}</span>
                  <span className="niche-progress"><span style={{ width: `${niche.editorialFit}%` }} /></span>
                  <span className="niche-candidate-meta"><span>{niche.pillars.slice(0, 2).join(" · ") || "piliers à définir"}</span><span>{niche.source === "desktop" ? "sync desktop" : "personnalisée"}</span></span>
                </button>
              ))}
            </>
          ) : null}
        </div>

        {selectedCustom ? (
          <div className="niche-inspector panel">
            <div className="section-heading compact-heading"><div><p className="eyebrow">{selectedCustom.source === "desktop" ? "NICHE DESKTOP" : "NICHE PERSONNALISÉE"}</p><h3>{selectedCustom.label}</h3></div><span className="fit-badge">{selectedCustom.editorialFit}/100</span></div>
            <NicheToChannelsBar nicheId={selectedCustom.id} nicheLabel={selectedCustom.label} channels={trackedChannels} />
            <div className="niche-inspector-block"><span>Promesse centrale</span><strong>{selectedCustom.promise || "À préciser."}</strong></div>
            <div className="niche-inspector-block"><span>Description</span><p>{selectedCustom.description || "Aucune description saisie."}</p></div>
            <div className="niche-inspector-block"><span>Piliers</span><div className="niche-pill-list">{selectedCustom.pillars.length ? selectedCustom.pillars.map((pillar) => <span key={pillar}>{pillar}</span>) : <span>À compléter</span>}</div></div>
          </div>
        ) : (
        <div className="niche-inspector panel">
          <div className="section-heading compact-heading"><div><p className="eyebrow">FICHE DE LA PISTE</p><h3>{selected.label}</h3></div><span className="fit-badge">{selected.editorialFit}/100</span></div>
          <NicheToChannelsBar nicheId={selected.id} nicheLabel={selected.label} channels={trackedChannels} />
          <div className="niche-inspector-block"><span>Promesse centrale</span><strong>{selected.promise}</strong></div>
          <div className="niche-inspector-columns">
            <div className="niche-inspector-block"><span>Public pressenti</span><p>{selected.audience}</p></div>
            <div className="niche-inspector-block"><span>Formats à tester</span><p>{selected.formats}</p></div>
          </div>
          <div className="niche-inspector-block"><span>Piliers possibles</span><div className="niche-pill-list">{selected.pillars.map((pillar) => <span key={pillar}>{pillar}</span>)}</div></div>

          <div className="coexistence-block">
            <div className="subsection-heading"><h4>Ce qui peut cohabiter</h4><span>même chaîne</span></div>
            <div className="coexistence-list">
              {selected.coexistence.map((option) => {
                const niche = getNicheById(option.nicheId);
                return <div className="coexistence-row" key={option.nicheId}>
                  <div><strong>{niche.label}</strong><p>{option.reason}</p></div>
                  <span className={`risk-badge risk-${option.risk}`}>{option.score} · {riskLabel[option.risk]}</span>
                </div>;
              })}
            </div>
          </div>

          <div className="content-mix-block">
            <div className="subsection-heading"><h4>Idées de contenu compatibles</h4><span>sujets + formats</span></div>
            <p className="content-mix-intro">Une même chaîne peut varier ses formats si elle garde le même public, la même promesse et le même univers. Voici ce qui peut être publié ensemble.</p>
            <div className="content-mix-grid">
              {selected.contentMix.map((mix) => (
                <article className="content-mix-card" key={mix.label}>
                  <div className="content-mix-card-top"><strong>{mix.label}</strong><span className={`mix-role ${mixRoleClass(mix.role)}`}>{mix.role}</span></div>
                  <p>{mix.coherence}</p>
                  <div className="content-mix-meta"><span>{mix.format}</span><span>{mix.cadence}</span></div>
                  <ul>{mix.examples.map((example) => <li key={example}>{example}</li>)}</ul>
                </article>
              ))}
            </div>
            <div className="content-mix-check"><strong>Test anti-contradiction</strong><p>Avant de publier, vérifier : est-ce le même spectateur qui peut apprécier ce sujet ? La vidéo renforce-t-elle la promesse centrale ? Le lien est-il compréhensible en une phrase ?</p></div>
          </div>

          <div className="niche-caution"><strong>Point de vigilance</strong><p>{selected.caution}</p></div>
          <div className="niche-references">
            <div className="niche-references-heading"><span>Références initiales</span><button className="niche-analyze-button" type="button" onClick={() => void analyzeReferences()} disabled={comparisonLoading}>{comparisonLoading ? "Collecte…" : comparison ? "Actualiser les données" : "Analyser les références"}</button></div>
            <div>{references.map((reference) => <a href={reference.url} key={reference.id} target="_blank" rel="noreferrer">{reference.handle} ↗</a>)}</div>
          </div>

          {comparisonError ? <div className="comparison-error" role="alert">{comparisonError}</div> : null}
          {comparison ? <ReferenceComparisonPanel comparison={comparison} /> : <p className="comparison-empty">La collecte compare un petit échantillon public : vues récentes, cadence, part de Shorts et thèmes détectés.</p>}
        </div>
        )}
      </div>

      <p className="niche-lab-footnote">Classification initiale basée sur les liens du projet. Avant toute décision, comparer les titres, les formats, la cadence et les performances récentes de chaque chaîne.</p>
    </section>
  );
}

function NicheSummary({ value, label, detail, tone }: { value: string; label: string; detail: string; tone: string }) {
  return <article className={`niche-summary ${tone}`}><strong>{value}</strong><span>{label}</span><small>{detail}</small></article>;
}

function mixRoleClass(role: string) {
  if (role === "cœur") return "mix-core";
  if (role === "adjacent") return "mix-adjacent";
  return "mix-experiment";
}

function ReferenceComparisonPanel({ comparison }: { comparison: ReferenceComparison }) {
  const successful = comparison.results.filter((result) => result.ok && result.data).length;
  return <div className="reference-comparison">
    <div className="subsection-heading"><h4>Lecture des références</h4><span>{successful}/{comparison.results.length} disponibles · {formatDate(comparison.capturedAt)}</span></div>
    <div className="reference-comparison-list">
      {comparison.results.map((result) => <ReferenceComparisonRowView key={result.referenceId} result={result} />)}
    </div>
    <p className="comparison-source-note">{comparison.sourceNote}</p>
  </div>;
}

function ReferenceComparisonRowView({ result }: { result: ReferenceComparisonRow }) {
  if (!result.ok || !result.data) {
    return <div className="reference-comparison-row comparison-failed"><div><strong>{result.referenceId}</strong><small>lecture impossible</small></div><span>{result.error || "Erreur inconnue"}</span></div>;
  }

  const data = result.data;
  return <div className="reference-comparison-row">
    <div className="reference-comparison-name"><strong>{data.name}</strong><small>{data.handle} · {data.sampleSize} vidéos récentes</small></div>
    <div className="reference-metric"><span>vues médianes</span><strong>{formatCompact(data.medianViews)}</strong></div>
    <div className="reference-metric"><span>cadence</span><strong>{data.postsLast30Days} / 30 j</strong></div>
    <div className="reference-metric"><span>Shorts</span><strong>{data.shortShare === null ? "—" : `${data.shortShare} %`}</strong></div>
    <div className="reference-metric"><span>vues / abonnés</span><strong>{data.medianViewsPerSubscriber === null ? "—" : `${data.medianViewsPerSubscriber} %`}</strong></div>
    <div className="reference-themes"><span>{data.themes.slice(0, 2).join(" · ") || "Thèmes à préciser"}</span><small>{data.latestVideoTitle || "Dernière vidéo non disponible"}</small></div>
  </div>;
}
