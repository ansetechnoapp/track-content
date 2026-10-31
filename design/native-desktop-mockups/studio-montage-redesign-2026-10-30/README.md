# Refonte visuelle et ergonomique du Studio de montage — Montage vidéo

**Date : 30 octobre 2026**  
**Périmètre : Vue centrale « Montage vidéo » du Studio de montage natif Track Content Desktop (Rust/egui)**  
**Maquette de référence :** [`mockup/studio-montage-redesign.png`](mockup/studio-montage-redesign.png) (1919 × 1027 px)  
**Capture baseline :** [`baseline/user-reference.png`](baseline/user-reference.png)

---

## 1. Intention et Cadrage

L'utilisateur a autorisé la refonte de l'apparence et de la présentation du Studio de montage, en retenant en priorité la vue centrale **Montage vidéo** (le cœur de l'atelier de montage NLE).

Cette maquette concrétise une direction visuelle moderne et professionnelle inspirée des meilleurs NLE de bureau (CapCut, DaVinci Resolve), en conservant **l'intégralité des fonctionnalités, commandes, données et contrôles existants**, mais en éliminant les défauts de hiérarchie visuelle, de double imbrication et de micro-contrastes du code antérieur.

---

## 2. Comparaison Capture de référence vs Code existant

| Zone / Contrôle | Capture baseline (`user-reference.png`) | Code existant (`editing_studio_*.rs`) | Défaut observé dans l'ancienne version |
| :--- | :--- | :--- | :--- |
| **Cadre général des panneaux** | Trois panneaux gris foncé séparés par un fond identique. | `editing_studio_composition_ui.rs:399` : un `egui::Frame` extérieur avec `.fill(PANEL)` englobe les 3 panneaux, qui ont eux-mêmes un `egui::Frame` avec `.fill(PANEL)`. | **Double imbrication plate** : les gouttières de 10 pt ressemblent à des couloirs gris boueux au lieu d'une séparation nette entre panneaux autonomes. |
| **En-tête du Studio** | Titre projet, 3 onglets soulignés, dropdown composition, Enregistrer, bouton Bibliothèque rouge à droite. | `editing_studio_ui.rs` & `editing_studio_composition_ui.rs:100-160`. | Manque d'aération ; les onglets de vue se mélangent avec le titre du projet et le sélecteur de composition. |
| **Panneau Médias (Gauche)** | Onglets Séquences/Médias, puis titre en turquoise `MÉDIAS DE LA COMPOSITION` avec `+ Importer ▾`. | `composition_workspace_panel()` (l. 766) + `composition_assets_panel_ui()`. | **Double en-tête redondant** : le titre en criard turquoise sous l'onglet Médias gaspille de l'espace vertical. Vaste zone vide non meublée en bas. |
| **Aperçu central (Player)** | Titre `APERÇU DU MONTAGE 576 × 1024` en turquoise, lecteur portrait 9:16 au centre, barre transport plate. | `preview_panel()` (l. 1335). | Le lecteur portrait 9:16 flottait sans bordure de cadre dans un rectangle sombre ; les contrôles de transport manquaient de contraste et de relief. |
| **Inspecteur (Droite)** | Titre `INSPECTEUR` en turquoise, gros bouton de partage, champs de saisie sans alignement clé/valeur strict. | `inspector_panel()` (l. 1400+). | Absence de regroupement thématique clair ; boutons et champs empilés de manière disparate. |
| **Timeline (Bas)** | Barre d'outils avec outils bruts, règle temporelle, 4 pistes avec icônes texte simples. | `draw_timeline_panel()` (l. 2572) & `editing_studio_rush_ui::toolbar()`. | Bordures des clips brutes, repères de temps peu contrastés, tête de lecture simple trait blanc. |

---

## 3. Décisions de conception et Spécification visuelle

### A. Système de surfaces & élévation (Tokens)
- **Fond d'espace de travail (`APP_BG`)** : `#131316` (noir neutre profond).
- **Corps des panneaux (`PANEL`)** : Dégradé vertical subtil `#212126` vers `#1B1B1F` dans la maquette, bordure 1 px `#2B2B32` et arrondi 8 px. Le code egui emploie un fond uni `#1B1B1F`.
- **En-tête de panneau unifié (`PANEL_HEADER`)** : Hauteur 38 px dans l’image, fond `#27272E` vers `#202025`, séparateur inférieur 1 px `#2C2C34`. Le code utilise un fond uni `#222228` et 38 points egui; le rapport physique/logique et le rendu post-build restent à vérifier.
- **Cartes internes & champs (`CARD_BG` / `INPUT_BG`)** : `#24242A` avec bordure `#34343E`.
- **Accentuation active (`ACCENT`)** : Turquoise vif `#00C1CD` et surbrillance `#00E5FF`.

### B. En-tête du Studio (Context Bar)
- **Titre & composition** : Titre du projet actif mis en valeur avec puce turquoise, accompagné du dropdown compact `Montage des rushs ▾`.
- **Sélecteur de vue segmented control** : `Montage vidéo` (actif avec fond `#25252C` et trait d'accent 2 px) \| `Frame sélectionnée` \| `Timeline` \| `Texte & audio`.
- **Sauvegarde** : Bouton `Enregistrer` avec pastille verte d'état `Enregistré`.
- **Groupe d'actions** : Accès aux vues (icône liste), `Importer des médias`, et bouton principal `Exporter la timeline` en turquoise plein `#00C1CD`.

### C. Panneau gauche (Séquences / Médias / Bibliothèque)
- Les trois onglets sont intégrés dans l'en-tête de panneau (38 px dans l’image), avec indicateur actif turquoise sous **Médias**; l’implémentation utilise 38 points egui.
- Sous-bandeau épuré : libellé sobre `SOURCES DU PROJET (2)` à gauche et bouton `+ Importer ▾` à droite.
- Cartes médias valorisées : vignette avec badge de durée `02:35`, titre en gras, badge coloré `VIDÉO` ou `AUDIO` et métadonnées techniques complètes.
- Zone vide équipée d'une zone de glisser-déposer élégante avec lignes pointillées et rappel des formats acceptés.

### D. Panneau central (Aperçu portrait 9:16)
- En-tête : Titre `Aperçu du montage` avec badge de résolution `576 × 1024`, boutons `Plein écran` et `Partager cet instant`.
- Toile de projection : Fond noir cinéma `#0A0A0D` avec cadre fin 2 px `#33333E` autour de la vidéo portrait pour simuler l'écran d'un smartphone.
- Barre de transport intégrée : Bouton Play, Stop, curseur de recherche du montage avec jauge turquoise, timecode monospace `02:05.366 / 02:35.366`, et bascule plein écran. Le curseur de recherche existant reste visible; il ne représente pas le volume.

### E. Panneau droit (Inspecteur)
- En-tête avec bouton `Partager cette sélection`.
- Fiche résumé du clip sélectionné avec icône de lecture, nom du média et nom exact de la piste. Le modèle ne distingue pas une piste « principale ».
- Carte d'information du partage de contexte avec lien direct `Ouvrir le dossier ↗`.
- Bloc **BORNES TEMPORELLES DU CLIP** : Alignement rigoureux en 2 colonnes (libellé à gauche, champ monospace centré à droite) pour `Position timeline`, `Entrée source`, `Durée`, et bouton de validation pleine largeur `Appliquer les bornes`.
- Bloc **CADRAGE & TRANSFORMATION** : Réglages d'échelle, position X/Y et opacité. Ils sont modifiables seulement lorsque la tête de lecture est dans le clip sélectionné; le mockup place la tête à `125.367 s` dans le clip de `105.200 s` à `145.400 s`.

### F. Timeline
- Barre d'outils ergonomique :
  - Gauche : Bouton `+ Piste`, séparateur, outil de sélection (actif en turquoise), cutter `✂`, scission tête de lecture `||→`, timecode actif `125.367 s`, saut `|→`.
  - Droite : Aimantation `🧲` (active), liaison `🔗`, zoom avec curseur et boutons `-` / `+`, ajustement `⛶`, et `Sélection de passages`.
- Règle temporelle : repères toutes les 10 secondes avec sous-graduations nettes et chiffres en monospace.
- Pistes : En-têtes à gauche avec poignée de déplacement `⠿`, cadenas, œil, haut-parleur et nom de piste.
- Clips : Découpage net avec bandeau supérieur d'en-tête, filmstrip de vignettes vidéo visible, et clip actif ceinturé par une lueur turquoise `#00E5FF` avec poignées de redimensionnement blanches.
- Tête de lecture : Aiguille blanche fine 1.5 px surmontée d'un curseur en diamant sur la règle.

---

## 4. Fichiers et artefacts produits

- Maquette finale : `design/native-desktop-mockups/studio-montage-redesign-2026-10-30/mockup/studio-montage-redesign.png`
- Script de génération déterministe Sharp/SVG : `render-mockup.mjs`
- Fiche de conception et spécification : `README.md`

## 5. Audit source — 31 octobre 2026

- La première version représentait le curseur de recherche comme un réglage de volume et le plaçait après le clip sélectionné. Le rendu et cette fiche affichent maintenant le curseur de recherche existant à `125.367 s`, dans le clip sélectionné.
- Le résumé du clip reprend uniquement le nom de piste fourni par le modèle; aucune piste n’est qualifiée de « principale » par convention.
- L’implémentation ajoute les en-têtes 38 points et les cartes de propriétés. La capture baseline reste antérieure à ces changements; aucun rendu de la fenêtre native actuelle ne confirme encore l’alignement aux pixels ni aux écrans DPI différents.
