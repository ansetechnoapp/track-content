"use client";

import { useState } from "react";
import Image from "next/image";
import styles from "./page.module.css";

const poses = [
  { index: 1, time: "0,00 s", name: "Mise en place", prompt: "De profil, le personnage reste debout à gauche du cadre, poids surtout sur la jambe droite, genoux légèrement fléchis et bras détendus." },
  { index: 2, time: "0,60 s", name: "Anticipation", prompt: "Le bassin descend subtilement, les genoux absorbent le poids et le torse prépare le départ sans glissement des pieds au sol." },
  { index: 3, time: "1,20 s", name: "Départ", prompt: "La jambe avant se lève, la jambe d’appui pousse au sol et les bras commencent un contre-balancement naturel." },
  { index: 4, time: "1,80 s", name: "Accélération", prompt: "La foulée s’allonge vers la droite ; le pied arrière quitte le sol après la poussée et les épaules restent opposées au bassin." },
  { index: 5, time: "2,40 s", name: "Contact", prompt: "Le pied avant atteint la peau de banane ; le bassin poursuit sa vitesse tandis que le pied perd son adhérence." },
  { index: 6, time: "3,00 s", name: "Déséquilibre", prompt: "Le bassin part en avant, le torse bascule en arrière et les deux bras s’écartent rapidement pour tenter de rétablir l’équilibre." },
  { index: 7, time: "3,60 s", name: "Chute", prompt: "Le corps pivote autour du bassin ; une jambe monte, l’autre se replie, et la tête suit la rotation du torse sans se détacher." },
  { index: 8, time: "4,20 s", name: "Impact", prompt: "Le haut du corps rencontre le sol, les bras amortissent partiellement l’impact et les jambes continuent par inertie vers le haut." },
  { index: 9, time: "4,97 s", name: "Immobilisation", prompt: "Après un petit rebond, le personnage reste au sol ; les membres se stabilisent et la peau de banane s’arrête à proximité." },
];

const masterPrompt = `Vidéo verticale 9:16 de 5,00 secondes, plan unique de profil, un seul stickman adulte clairement identifiable, proportions et longueurs des membres constantes. Décor clair, sol horizontal fixe, une seule peau de banane jaune posée devant lui. De 0,00 à 0,80 s : posture debout à gauche, poids sur la jambe droite, genoux légèrement fléchis, bras détendus. De 0,80 à 2,30 s : accélération vers la droite avec appuis alternés crédibles, poussée du pied arrière, phase de suspension courte, balancement opposé des bras et rotation naturelle du bassin. De 2,30 à 3,00 s : le pied avant touche la peau de banane et glisse ; le bassin conserve son inertie tandis que le torse tente de compenser. De 3,00 à 4,10 s : perte d’équilibre progressive, torse en arrière, bras écartés, bassin en avant, rotation continue du corps et chute soumise à la gravité. De 4,10 à 5,00 s : impact au sol, amortissement par les bras et le haut du corps, rebond limité des jambes puis stabilisation. Caméra latérale avec suivi doux et léger zoom arrière uniquement pour garder tous les membres dans le cadre. Continuité stricte entre toutes les images, contacts pieds-sol lisibles, vitesse et inertie cohérentes. Interdits : morphing, membre supplémentaire ou manquant, articulation cassée, changement de proportions, téléportation, glissement des pieds avant le contact, coupe, mouvement brusque de caméra, nouveau personnage ou objet, changement de décor ou vêtement, texte parasite, logo, visage ou mains déformés.`;

export default function StickmanMocapPage() {
  const [copied, setCopied] = useState<string | null>(null);

  async function copyText(id: string, value: string) {
    await navigator.clipboard.writeText(value);
    setCopied(id);
    window.setTimeout(() => setCopied((current) => current === id ? null : current), 1800);
  }

  return (
    <main className={styles.page}>
      <header className={styles.topbar}>
        <a href="/tools" className={styles.back}>← Outils</a>
        <span>Prototype mouvement · sans budget</span>
      </header>

      <section className={styles.hero}>
        <div className={styles.copy}>
          <span className={styles.eyebrow}>TEST 03 · CAPTURE DE MOUVEMENT RÉELLE</span>
          <h1>Le test scientifique de la peau de banane</h1>
          <p>
            Cette fois, les articulations ne sont pas animées à la main : les 150 images du stickman sont pilotées par une vraie capture de mouvement humaine. Le graphisme reste volontairement simple pour juger uniquement la qualité du mouvement.
          </p>
          <div className={styles.stats}>
            <span><strong>5,00 s</strong> durée</span>
            <span><strong>150</strong> images rendues</span>
            <span><strong>120 i/s</strong> source mocap</span>
            <span><strong>1080×1920</strong> MP4</span>
          </div>
          <div className={styles.actions}>
            <a className={styles.primary} href="/demos/stickman-mocap-5s.mp4" download>Télécharger le MP4</a>
            <a className={styles.secondary} href="/demos/stickman-mocap-5s.json" download>Télécharger les données</a>
            <a className={styles.secondary} href="/tools/stickman-template">Créer une scène avec ce personnage →</a>
          </div>
        </div>
        <div className={styles.playerShell}>
          <video className={styles.video} controls autoPlay loop muted playsInline poster="/demos/stickman-mocap-5s-poses/pose-01.png">
            <source src="/demos/stickman-mocap-5s.mp4" type="video/mp4" />
          </video>
        </div>
      </section>

      <section className={styles.truth}>
        <div>
          <span className={styles.eyebrow}>CE QUI CHANGE RÉELLEMENT</span>
          <h2>Des appuis et une chute issus d’un corps humain</h2>
        </div>
        <p>
          Les flexions, la poussée des jambes, le contrepoids des bras, la bascule du bassin et le rebond après impact proviennent du mouvement CMU Subject 90, Trial 17. Le cadrage et le dessin sont automatisés autour de ces coordonnées.
        </p>
      </section>

      <section className={styles.promptSection}>
        <div className={styles.sectionTitle}>
          <div>
            <span className={styles.eyebrow}>CONSIGNE AUTOMATISABLE</span>
            <h2>Prompt complet de continuité</h2>
          </div>
          <button type="button" onClick={() => copyText("master", masterPrompt)}>{copied === "master" ? "Copié ✓" : "Copier le prompt"}</button>
        </div>
        <pre>{masterPrompt}</pre>
      </section>

      <section className={styles.posesSection}>
        <div className={styles.sectionTitle}>
          <div>
            <span className={styles.eyebrow}>9 POSITIONS DE CONTRÔLE</span>
            <h2>La chute, étape par étape</h2>
          </div>
          <p>Chaque image est consultable et téléchargeable ici.</p>
        </div>
        <div className={styles.grid}>
          {poses.map((pose) => {
            const index = String(pose.index).padStart(2, "0");
            const image = `/demos/stickman-mocap-5s-poses/pose-${index}.png`;
            return (
              <article className={styles.card} key={pose.index}>
                <a href={image} target="_blank" rel="noreferrer" className={styles.imageLink}>
                  <Image src={image} alt={`Pose ${pose.index} — ${pose.name}`} width={1080} height={1920} />
                </a>
                <div className={styles.cardBody}>
                  <div className={styles.poseHeading}>
                    <span>POSE {index}</span>
                    <time>{pose.time}</time>
                  </div>
                  <h3>{pose.name}</h3>
                  <p>{pose.prompt}</p>
                  <div className={styles.cardActions}>
                    <button type="button" onClick={() => copyText(index, pose.prompt)}>{copied === index ? "Copié ✓" : "Copier la consigne"}</button>
                    <a href={image} download={`stickman-mocap-pose-${index}.png`}>Télécharger</a>
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      </section>

      <footer className={styles.source}>
        <div>
          <strong>Source du mouvement</strong>
          <span>CMU Graphics Lab Motion Capture Database · Subject 90 · Trial 17 “BannanaPeelSlip”</span>
        </div>
        <div>
          <strong>Licence annoncée</strong>
          <span>Le jeu de mouvements est libre pour tous usages.</span>
        </div>
        <a href="https://mocap.cs.cmu.edu/search.php?subjectnumber=90" target="_blank" rel="noreferrer">Consulter la source officielle ↗</a>
      </footer>
    </main>
  );
}
