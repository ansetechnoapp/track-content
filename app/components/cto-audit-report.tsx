"use client";

import { useState } from "react";
import Image from "next/image";
import { auditDate, auditSummary, auditTitle, auditToMarkdown, findings, sections, technicalSources } from "../features/analysis/cto-audit";
import type { StudioRoute } from "../features/studio/studio-session";

const captures = [
  { title: "Arbre de pensée · V3", image: "arbre.png", caption: "L’intention éditoriale et la variante choisie." },
  { title: "Production Studio · V2", image: "studio.png", caption: "Le projet de rénovation et ses douze images (ancien découpage à sept scènes dans la sauvegarde)." },
  { title: "AI Operations Deck", image: "deck.png", caption: "Les six scènes de cabane de la démonstration." }
];

export default function CtoAuditReport({ embedded = false, onNavigate }: { embedded?: boolean; onNavigate?: (next: Partial<StudioRoute>) => void } = {}) {
  const [showTarget, setShowTarget] = useState(false);
  const [notice, setNotice] = useState("");

  async function copyReport() {
    try {
      await navigator.clipboard.writeText(auditToMarkdown());
      setNotice("Analyse complète copiée en Markdown.");
    } catch {
      setNotice("La copie automatique est indisponible. Utilise Télécharger l’analyse ; le contenu reste aussi sélectionnable sur cette page.");
    }
  }

  function downloadReport() {
    const url = URL.createObjectURL(new Blob([auditToMarkdown()], { type: "text/markdown;charset=utf-8" }));
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = "analyse-cto-arbre-studio-deck-2026-08-31.md";
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    setNotice("Téléchargement de l’analyse demandé.");
  }

  return <main className={`cto-report ${embedded ? "cto-report-embedded" : ""}`} id="cto-top">
    <header className="cto-topbar"><>{onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "idea" })}>← Arbre de pensée</button> : <a href="/v3">← Arbre de pensée</a>}</><nav aria-label="Espaces analysés">{onNavigate ? <><button type="button" onClick={() => onNavigate({ environment: "production" })}>Studio</button><button type="button" onClick={() => onNavigate({ environment: "operations" })}>Deck</button></> : <><a href="/v2">Studio</a><a href="/v2/dola">Deck</a></>}</nav><span>ANALYSE CTO · {auditDate}</span></header>
    <div className="cto-heading"><div><p className="cto-eyebrow">ARCHITECTURE & CONTINUITÉ</p><h1>{auditTitle}</h1><p>{auditSummary}</p></div><div className="cto-actions"><button type="button" onClick={copyReport}>Copier l’analyse</button><button className="cto-primary" type="button" onClick={downloadReport}>Télécharger l’analyse .md</button></div></div>
    <p className="cto-notice" role="status">{notice || "Audit initial conservé ci-dessous · parcours unifié disponible · budget 0 €"}</p>
    <section className="production-editor"><h2>État après intégration</h2><p>Le shell Studio porte désormais l’Arbre, le Production Studio, le Deck, Motion et Atlas dans un même parcours. Le changement d’environnement met à jour l’URL avec l’historique du navigateur, sans rechargement de page ; le projet actif et le centre de synchronisation restent visibles.</p><p>L’Arbre, le Studio et le Deck partagent le projet métier, les scènes, les prompts et les retours via le registre D1. Les environnements Motion et Atlas conservent leurs réglages propres par projet. Les médias binaires restent locaux et ne sont pas inclus dans le registre partagé ; le ZIP et CapCut restent les étapes de sauvegarde et de montage prévues.</p><p>Le rapport ci-dessous conserve les constats de l’audit initial et sert de traçabilité. Pour le fonctionnement actuel et ses limites, consulte {onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "tools", tool: "guide" })}>le guide du parcours commun</button> : <a href="/v2/guide">le guide du parcours commun</a>}.</p>{onNavigate ? <button type="button" onClick={() => onNavigate({ environment: "idea", projectId: "maison-renovee-verticale", ideaId: "renovation-thought" })}>Ouvrir l’idée de rénovation →</button> : <a href="/v3?ideaId=renovation-thought">Ouvrir l’idée de rénovation →</a>}</section><nav className="cto-index" aria-label="Sommaire de l’analyse"><a href="#constats">10 constats</a><a href="#decision">Architecture</a><a href="#modele">Modèle de données</a><a href="#flux">Parcours cible</a><a href="#migration">Ordre de réalisation</a><a href="#recette">Critères de réussite</a><a href="#portee">Vérifications</a></nav>

    <section className="cto-flow-panel" aria-labelledby="cto-flow-title">
      <div className="cto-section-heading"><div><p className="cto-eyebrow">LA RUPTURE À RÉPARER</p><h2 id="cto-flow-title">{showTarget ? "Trois vues du même dossier" : "Trois mémoires séparées"}</h2></div><div className="cto-switch" aria-label="Comparer l’état actuel et la cible"><button type="button" aria-pressed={!showTarget} onClick={() => setShowTarget(false)}>Avant intégration</button><button type="button" aria-pressed={showTarget} onClick={() => setShowTarget(true)}>Architecture commune</button></div></div>
      <div className={`cto-flow ${showTarget ? "target" : "current"}`}>
        <article><span>01 · EXPLORER</span><h3>Arbre de pensée</h3><p>{showTarget ? "Idée, variante et retour d’expérience liés au projet." : "Un état navigateur. Des assets du modèle initial."}</p><code>{showTarget ? "ideaId · variantId" : "track-content-v3-thought-tree-v1"}</code></article>
        <article><span>02 · PRÉPARER</span><h3>Production Studio</h3><p>{showTarget ? "Brief et scènes communs. Prompts versionnés, avancement réel." : "Projets locaux + API D1. Douze scènes de rénovation."}</p><code>{showTarget ? "projectId · sceneId" : "track-content-production-studio-v1"}</code></article>
        <article><span>03 · PRODUIRE & VÉRIFIER</span><h3>Operations Deck</h3><p>{showTarget ? "Essais et vrais clips. Décision sur le fichier exact." : "Six scènes de cabane. États de démonstration par fournisseur."}</p><code>{showTarget ? "attemptId · assetId · reviewId" : "ai-operations-deck-state-v3-*"}</code></article>
      </div>
      <div className={`cto-data-hub ${showTarget ? "connected" : ""}`}><strong>{showTarget ? "↕ Service métier commun · révisions · sauvegarde · notifications ↕" : "Liens de navigation ≠ transfert de données"}</strong><p>{showTarget ? "Les résultats remontent au Studio et à l’idée. Les médias retenus forment un pack pour le montage manuel dans CapCut." : "Le même titre ou la même image ne garantit ni une identité commune, ni une mise à jour partagée."}</p></div>
      <small>Le mode Cible illustre l’architecture recommandée. Il ne modifie aucun projet.</small>
    </section>

    <details className="cto-captures"><summary>Consulter les trois captures analysées</summary><p>Captures d’interface fournies par l’utilisateur. Aucun prompt de génération associé.</p><div className="cto-capture-grid">{captures.map(c => <figure key={c.image}><a href={`/analyses/cto-2026-08-31/${c.image}`} target="_blank" rel="noreferrer"><Image src={`/analyses/cto-2026-08-31/${c.image}`} alt={`Capture analysée : ${c.title}`} width={1920} height={c.image === "studio.png" ? 2102 : c.image === "arbre.png" ? 1141 : 1504} unoptimized /></a><figcaption><strong>{c.title}</strong><span>{c.caption}</span><a href={`/analyses/cto-2026-08-31/${c.image}`} download={c.image}>Télécharger la capture</a></figcaption></figure>)}</div></details>

    <section id="constats" className="cto-section"><p className="cto-eyebrow">DIAGNOSTIC ÉTAYÉ</p><h2>Les dix constats à traiter</h2><p>P0 : avant utilisation réelle du parcours. P1 : avant raccordement fiable. Ouvre un constat pour lire sa preuve et la correction proposée.</p><div className="cto-findings">{findings.map(f => <details key={f.id} open={f.priority === "P0"}><summary><span className={`cto-priority ${f.priority.toLowerCase()}`}>{f.priority}</span><strong>{f.id} · {f.title}</strong></summary><div className="cto-finding-body"><p><b>Constat.</b> {f.observed}</p><p><b>Conséquence.</b> {f.impact}</p><p><b>Recommandation.</b> {f.recommendation}</p><p className="cto-evidence"><b>Preuve dans le code.</b> {f.evidence}</p></div></details>)}</div></section>

    {sections.map(section => <section key={section.id} id={section.id} className="cto-section"><h2>{section.title}</h2>{section.paragraphs.map(p => <p key={p}>{p}</p>)}{section.table ? <div className="cto-table-scroll" role="region" aria-label={`Tableau : ${section.title}`}><table><thead><tr>{section.table.headers.map(h => <th scope="col" key={h}>{h}</th>)}</tr></thead><tbody>{section.table.rows.map(row => <tr key={row[0]}>{row.map((cell, i) => i === 0 ? <th scope="row" key={i}>{cell}</th> : <td key={i}>{cell}</td>)}</tr>)}</tbody></table></div> : null}{section.bullets ? <ul>{section.bullets.map(b => <li key={b}>{b}</li>)}</ul> : null}{section.id === "synchronisation" || section.id === "stockage" ? <div className="cto-inline-sources">{technicalSources.filter(s => section.id === "stockage" ? s.title.startsWith("Cloudflare") : s.title.startsWith("MDN")).map(s => <a href={s.url} key={s.url} target="_blank" rel="noreferrer">{s.title} ↗</a>)}</div> : null}</section>)}
    <footer className="cto-footer"><p><strong>Premier objectif concret :</strong> choisir une variante dans la V3, produire et valider un seul vrai clip, puis retrouver sa preuve et son enseignement dans les trois espaces.</p><div className="cto-actions"><button type="button" onClick={downloadReport}>Télécharger l’analyse complète</button><a href="#cto-top">Retour en haut ↑</a></div></footer>
  </main>;
}
