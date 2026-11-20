# Spécification d'Implémentation — Refonte Parité CapCut

## 1. Jetons visuels et dimensions (egui)

| Jeton / Propriété | Valeur Hex | Rust `egui::Color32` | Usage |
|---|---|---|---|
| **Fond général fenêtre** | `#121214` | `egui::Color32::from_rgb(18, 18, 20)` | Fond principal de l'application |
| **Fond des panneaux** | `#16161A` | `egui::Color32::from_rgb(22, 22, 26)` | Conteneurs gauche (Bibliothèque) et droite (Inspecteur) |
| **Fond des cartes / modules**| `#1C1C22` | `egui::Color32::from_rgb(28, 28, 34)` | Cartes de séquences, cartes de détails inspecteur |
| **Fond des contrôles / inputs**| `#202026` | `egui::Color32::from_rgb(32, 32, 38)` | Barre de recherche, boutons de transport, badges |
| **Séparateurs / Bordures** | `#26262B` | `egui::Color32::from_rgb(38, 38, 43)` | Lignes de délimitation de 1px entre panneaux |
| **Accent principal (Cyan)** | `#00C1CD` | `egui::Color32::from_rgb(0, 193, 205)` | Playhead, sélection active, boutons primaires |
| **Accent vif (Cyan lumineux)**| `#00E5FF` | `egui::Color32::from_rgb(0, 229, 255)` | Survol, texte actif, timecode courant |
| **Texte principal** | `#F0F0F5` | `egui::Color32::from_rgb(240, 240, 245)` | Titres de séquences, valeurs de l'inspecteur |
| **Texte secondaire** | `#A0A0B0` | `egui::Color32::from_rgb(160, 160, 176)` | Libellés clés, descriptions de séquences |
| **Texte discret / Labels** | `#6E6E7C` | `egui::Color32::from_rgb(110, 110, 124)` | Unités, aide raccourcis, timecode total |

---

## 2. Modifications Rust dans `native/track-content-desktop`

### A. Affichage contextuel de la Zone In/Out (`src/app/editing_studio_composition_ui/work_area.rs`)
- **Problème identifié :** Dans `draw_hud()`, quand `workspace.composition.work_area.is_none()`, le code affiche :
  ```rust
  ui.horizontal(|ui| {
      ui.label(egui::RichText::new("Zone In/Out").color(TEXT_MUTED));
      ui.label(egui::RichText::new("I · O · X").monospace().color(TEXT_DISABLED));
      ui.label("Marque une plage pour afficher ses actions rapides.");
  });
  return;
  ```
  Cela crée une barre permanente occupant de la hauteur sur toute la largeur de l'écran, même sans plage In/Out (comme encadré en jaune dans l'Image 4 de l'utilisateur).
- **Correction :** Si `workspace.composition.work_area.is_none()`, retourner immédiatement sans allouer d'espace (`return;`).
- **Comportement contextuel résultant :**
  - Sans plage In/Out active : la règle temporelle démarre directement sous la barre d'outils, éliminant tout espace vide ou texte parasite.
  - Dès que l'utilisateur appuie sur `I` ou `O` : le HUD `ZONE IN ... OUT ...` s'affiche avec ses actions rapides (Animer, B-roll, Couper audio, Marqueurs).

### B. Inspecteur : Détails du Projet quand aucun clip n'est sélectionné (`src/app/editing_studio_composition_ui.rs`)
- **Problème identifié :** Dans `editing_studio_composition_ui.rs:4948`, la branche `None =>` affiche 3 lignes de texte brut dans un grand espace vide.
- **Correction :** Remplacer ce bloc par une vue complète **Détails du projet** style CapCut :
  1. En-tête de section avec sous-titre cyan `SPÉCIFICATIONS DU MONTAGE`.
  2. Grille de propriétés stylisée à deux colonnes (libellé discret à gauche, valeur claire à droite) :
     - **Nom :** Titre du projet / composition.
     - **Emplacement :** Chemin canonique du projet.
     - **Format & Ratio :** Badge 16:9 ou 9:16.
     - **Résolution :** `largeur × hauteur` (ex: `1920 × 1080`).
     - **Cadence :** `fps` (ex: `60.00 i/s`).
     - **Espace colorimétrique :** `Rec. 709 SDR`.
  3. Carte `RESSOURCES DU PROJET` :
     - **Médias utilisés :** Décompte exact des assets et clips.
     - **Organisation :** Nombre de pistes vidéo et audio.
     - **Moteur de sortie :** HyperFrames.
  4. Bouton d'action sobre `⚙ Modifier les paramètres du projet`.
  5. Message d'indication contextuel en bas : `💡 Astuce : Sélectionne un clip sur la timeline pour ajuster ses propriétés.`

### C. Outils de Zoom de la Timeline (`src/app/editing_studio_rush_ui.rs`)
- **Problème identifié :** `TimelineIcon::ZoomIn` et `TimelineIcon::ZoomOut` peignent un cercle avec un manche diagonal qui ressemble à la lettre majuscule `Q` à petite taille (`Q [---O---] Q`).
- **Correction :**
  - Remplacer le dessin de `ZoomOut` par un symbole horizontal net `−` (minus) centré.
  - Remplacer le dessin de `ZoomIn` par une croix nette `+` (plus) centrée.
  - Conserver l'icône d'ajustement `↔` (`TimelineIcon::Fit`) qui est déjà claire.
  - Résultat : une barre de zoom professionnelle `− [══════●══════] + ↔` identique à CapCut.
