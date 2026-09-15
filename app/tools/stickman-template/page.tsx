"use client";

import Image from "next/image";
import { useState } from "react";
import styles from "./page.module.css";

const presets = [
  { id: "signature", label: "Signature jaune", description: "Silhouette noire, visage expressif, mains lisibles et foulard jaune.", accent: "#ffc928", accessory: "Foulard" },
  { id: "ink", label: "Encre pure", description: "Version sobre et presque monochrome pour les scènes pédagogiques.", accent: "#f6f1e8", accessory: "Aucun" },
  { id: "business", label: "Mini-business", description: "Même mouvement, avec une cravate rouge pour les histoires de travail.", accent: "#ff5d5d", accessory: "Cravate" },
];

const reusePrompt = `Personnage stickman original du projet : silhouette noire compacte et arrondie, tête ronde crème bordée de noir, cheveux en trois petites mèches, yeux ovales très lisibles, sourcils expressifs et bouche capable de sourire, s’inquiéter ou réagir à l’impact. Bras et jambes épais avec extrémités arrondies, mains simplifiées à trois doigts, pieds ovales qui gardent le contact avec le sol. Ajouter un seul accent graphique constant selon le preset choisi : foulard jaune signature, aucun accessoire encre pure ou cravate rouge mini-business. Conserver exactement les proportions, la forme de la tête, l’épaisseur des membres, les couleurs et l’accessoire pendant toute la scène. Le mouvement doit venir des données mocap ou des poses clés, jamais d’un morphing libre.`;

export default function StickmanTemplatePage() {
  const [copied, setCopied] = useState(false);
  const [selected, setSelected] = useState("signature");

  async function copyPrompt() {
    await navigator.clipboard.writeText(reusePrompt);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1800);
  }

  return (
    <main className={styles.page}>
      <header className={styles.topbar}>
        <a href="/tools/stickman-mocap" className={styles.back}>← Test mouvement</a>
        <span>TEMPLATE RÉUTILISABLE · PERSONNAGE ORIGINAL</span>
      </header>

      <section className={styles.hero}>
        <div>
          <span className={styles.eyebrow}>IDENTITÉ VISUELLE DU PROJET</span>
          <h1>Notre stickman, enfin reconnaissable.</h1>
          <p>
            J’ai synthétisé vos références en un personnage vectoriel original : silhouette noire lisible, tête ronde expressive, mains et pieds visibles, puis un accent de couleur qui permet d’identifier notre série sans dépendre d’une image fixe.
          </p>
          <div className={styles.tags}>
            <span>Rig animé par mocap</span><span>SVG vectoriel</span><span>3 presets</span><span>0 €</span>
          </div>
          <div className={styles.actions}>
            <a href="/demos/stickman-mocap-5s.mp4" download className={styles.primary}>Télécharger le test personnalisé</a>
            <a href="/demos/stickman-mocap-5s.json" download className={styles.secondary}>Télécharger le manifeste</a>
          </div>
        </div>
        <div className={styles.preview}>
          <video controls autoPlay loop muted playsInline poster="/demos/stickman-mocap-5s-poses/pose-01.png">
            <source src="/demos/stickman-mocap-5s.mp4" type="video/mp4" />
          </video>
          <div className={styles.previewCaption}>Version actuelle : <strong>Signature jaune</strong></div>
        </div>
      </section>

      <section className={styles.referenceNote}>
        <div>
          <span className={styles.eyebrow}>SYNTHÈSE DES RÉFÉRENCES FOURNIES</span>
          <h2>Ce que nous gardons</h2>
        </div>
        <div className={styles.referenceGrid}>
          <div><strong>Silhouette</strong><span>corps plein et épais des silhouettes noires</span></div>
          <div><strong>Expression</strong><span>visage rond, yeux, sourcils et bouche lisibles</span></div>
          <div><strong>Action</strong><span>bras, jambes, mains et pieds capables de raconter une action</span></div>
          <div><strong>Signature</strong><span>un accessoire ou une couleur stable selon le template</span></div>
        </div>
      </section>

      <section className={styles.presets}>
        <div className={styles.sectionTitle}>
          <div><span className={styles.eyebrow}>CONTRAT DE RÉUTILISATION</span><h2>Un même rig, plusieurs histoires</h2></div>
          <p>Le mouvement reste identique ; seule l’identité graphique change.</p>
        </div>
        <div className={styles.presetGrid}>
          {presets.map((preset) => (
            <button type="button" key={preset.id} className={`${styles.preset} ${selected === preset.id ? styles.selected : ""}`} onClick={() => setSelected(preset.id)}>
              <span className={styles.swatch} style={{ background: preset.accent }} />
              <strong>{preset.label}</strong>
              <span>{preset.description}</span>
              <small>Accent : {preset.accessory}</small>
            </button>
          ))}
        </div>
        <div className={styles.selectedNote}>
          Preset sélectionné : <strong>{presets.find((preset) => preset.id === selected)?.label}</strong>. Ce choix sera transmis au renderer dans le prochain rendu de scène.
        </div>
      </section>

      <section className={styles.contract}>
        <div className={styles.sectionTitle}>
          <div><span className={styles.eyebrow}>PROMPT DE COHÉRENCE</span><h2>À réutiliser pour chaque scène</h2></div>
          <button type="button" onClick={copyPrompt}>{copied ? "Copié ✓" : "Copier le prompt"}</button>
        </div>
        <pre>{reusePrompt}</pre>
      </section>

      <section className={styles.next}>
        <div>
          <span className={styles.eyebrow}>SUITE DU PLAN</span>
          <h2>Le template est prêt pour notre première vraie histoire.</h2>
          <p>La prochaine étape est de choisir un sujet drôle, écrire les scènes, puis produire la minute complète en réutilisant ce personnage et le rig mocap.</p>
        </div>
        <Image src="/demos/stickman-mocap-5s-poses/pose-05.png" alt="Stickman personnalisé au moment du contact" width={540} height={960} />
      </section>
    </main>
  );
}
