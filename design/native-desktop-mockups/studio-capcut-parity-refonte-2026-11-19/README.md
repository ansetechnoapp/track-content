# Refonte Parité CapCut — Studio de Montage Track Content — 19 novembre 2026

## 1. Demande utilisateur & Diagnostic

### Enregistrement vidéo de référence
- **Fichier fourni :** `C:\Users\kevin\Downloads\Enregistrement 2026-11-19 212809.mp4` (durée 2 min 56 s, résolution 1918 × 1026, 30 fps).
- **Contenu :** Démonstration en direct de l'application **CapCut Desktop** (la référence professionnelle de montage vidéo grand public/créateurs).
- **Problématique formulée par l'utilisateur :**
  > « ce qui m'intéresse ici [...] dans cette présentation vidéo, que je ne retrouve pas dans mon logiciel est le visuel, la structure, l'architecture, la présentation, la gestion des icônes, savoir comment gérer les espacements, les bordures, ne rien laisser vide, savoir quand faire apparaître un outil ou un texte, il y a plein de défauts je te laisse gérer cela et tout corriger »
- **Captures utilisateur annotées (Track Content) :**
  - **Image 1 (`media_...dc7e5917.png`)** : Cadre jaune entourant l'ensemble de la zone de travail du Studio de montage (mise en évidence du manque de structure globale, de contraste et d'élégance).
  - **Image 4 (`media_...9474a10c.png`)** : Cadre jaune ciblant précisément la bannière :
    `Zone In/Out • 0 • x Marque une plage pour afficher ses actions rapides.`
    Ce texte statique et encombrant pollue la timeline en permanence même lorsqu'aucune plage In/Out n'est définie.

---

## 2. Confrontation détaillée : CapCut (Vidéo) vs Track Content (Captures & Code)

| Axe d'analyse | Observé dans CapCut (`Enregistrement 2026-11-19 212809.mp4`) | État actuel dans Track Content (`editing_studio_composition_ui.rs`) | Solution & Correction appliquée |
|---|---|---|---|
| **1. Structure & Architecture** | Découpage net en 4 quadrants majeurs : Haut Gauche (Ressources/Séquences), Haut Centre (Lecteur 16:9 + Transport), Haut Droite (Inspecteur contextuel), Bas (Timeline multipiste + Toolbar dédiée). Zéro espace mort. | Panneaux déséquilibrés, lecteur mal calé avec letterbox grise, texte brut flottant dans l'inspecteur, timeline écrasée ou vide en bas. | Quadrants normalisés aux ratios professionnels (G: 440px, C: 1020px, D: 460px, Bas: 532px). Séparations 1px discrètes (`#26262B`). |
| **2. Gestion du vide (« Ne rien laisser vide »)** | Quand aucun clip n'est sélectionné, l'Inspecteur affiche l'onglet **Détails** : fiche technique complète du projet (Nom, Format, Résolution, FPS, Espace colorimétrique, Médias utilisés, Bouton Modifier). L'onglet Séquences liste des cartes structurées. | Inspecteur quasiment vide : 3 lignes de texte non stylisé ("Sélectionne un élément...", "7 médias utilisés..."). Panneau Séquences vide avec 1 bouton désactivé. | Implémentation d'une fiche **Détails du projet** en grille 2 colonnes dans l'Inspecteur vide, et cartes de séquences avec vignettes et durées à gauche. |
| **3. Affichage contextuel (« Quand faire apparaître un outil ou un texte »)** | Les aides et bannières n'apparaissent qu'en réaction directe à une action. Pas de bandeau permanent parasite au-dessus de la règle temporelle. | `work_area.rs:34` affiche en permanence la barre textuelle `Zone In/Out • Marque une plage...` sur toute la largeur de l'écran, volant 24px à la timeline. | **Suppression du rendu passif** : si `work_area.is_none()`, aucun widget n'est dessiné. La barre In/Out n'apparaît que lorsqu'une plage In ou Out est active (`I` ou `O`). |
| **4. Gestion des icônes** | Bibliothèque d'icônes vectorielles homogènes (16x16 / 18x18, trait 1.5px). Boutons de zoom dédiés `−` et `+` autour du curseur de zoom. | Utilisation de glyphes textuels et d'un zoom affichant la lettre `Q` de part et d'autre du slider (`TimelineIcon::ZoomIn/ZoomOut` dessinés comme des loupes ressemblant à un Q). | Remplacement des icônes de zoom par de vrais boutons graphiques `−` (minus) et `+` (plus), et icône d'ajustement `↔` nette. |
| **5. Espacements & Bordures** | Espacements modulaires réguliers (padding interne 12px/8px, marges de cartes 6px/8px). Bordures subtiles 1px (`#26262B`) sur fond sombre profond (`#121214`). | Bordures inégales, contrastes parfois criards (cyan sur saturé, texte cyan sur fond noir pur), absence de padding structuré dans les fiches. | Application du système de jetons sombres unifiés (`#121214`, `#16161A`, `#1C1C22`, `#26262B`) avec coins arrondis constants (4px/6px). |
| **6. Visuel & Présentation** | Micro-typographie soignée, badges de statut (`16:9`, `02:14`, `Full HD`), timecode monospace précis, vumètre stéréo vert/orange/rouge intégré. | Typographie basique egui, absence de hiérarchie visuelle, vumètre basique ou absent de la barre de transport. | Intégration de badges de métadonnées, timecode monospace `Consolas`, et vumètre stéréo étalonné en dB dans la barre de transport. |

---

## 3. Livrables de la Maquette

- [render-mockup.mjs](render-mockup.mjs) : Script de génération vectorielle et matricielle haute définition (Sharp).
- [mockup-proposal-1920x1080.svg](mockup-proposal-1920x1080.svg) : Fichier SVG source complet à 1920 × 1080.
- [mockup-proposal-1920x1080.png](mockup-proposal-1920x1080.png) : Rendu PNG haute résolution validé visuellement.
- [implementation-spec.md](implementation-spec.md) : Spécification technique des modifications Rust à appliquer dans `native/track-content-desktop/src/app/`.
