# Studio de montage — grammaire visuelle CapCut — 28 octobre 2026

Cette vague applique la grammaire visuelle de la capture CapCut fournie par l’utilisateur à l’écran **Studio de montage**, sans changer de comportement : libellés, contrôles, ordre, états, raccourcis, règles de glissement et persistance restent ceux du produit. La structure fonctionnelle de Track Content est conservée ; seules les surfaces, la typographie, la densité, le chrome et les couleurs changent.

## Preuves et documents

| Document | Contenu |
|---|---|
| [`INVENTORY.md`](INVENTORY.md) | inventaire code ↔ capture, mesures CapCut, contrôles absents justifiés, écarts de périmètre, revue des maquettes |
| [`TOKENS.md`](TOKENS.md) | palette cible, contrastes mesurés, typographie, géométrie, spécification d’implémentation |
| [`render-studio-mockups.mjs`](render-studio-mockups.mjs) | renderer déterministe sharp + SVG des deux maquettes |
| [`timeline-restyle-1920x1028.png`](timeline-restyle-1920x1028.png) | maquette — vue **Timeline** |
| [`text-audio-restyle-1920x1028.png`](text-audio-restyle-1920x1028.png) | maquette — vue **Texte & audio** |
| [`baseline/timeline/editing-studio-timeline.png`](baseline/timeline/editing-studio-timeline.png) | capture native de référence — vue Timeline |
| [`baseline/text-audio/editing-studio-text-audio.png`](baseline/text-audio/editing-studio-text-audio.png) | capture native de référence — vue Texte & audio |

Les deux maquettes et les deux captures montrent la même fenêtre de 1920 × 1028, le projet synthétique `gui-fixture` et la fixture `composition` (`Diagnostic natif — fixture synthétique`, `Montage multi-assets`, `La bouteille semble ordinaire.`). Aucune donnée de projet réelle n’est représentée. Les captures natives proviennent de l’exécutable diagnostique `abb5862e…` du 28 octobre 2026 ; les SHA-256 de toutes les preuves sont dans l’[inventaire](INVENTORY.md#objet-et-preuves).

## Ce que montrent les maquettes

- **Timeline** : bande d’en-tête sombre, titre et actions alignés, onglets de vue soulignés, barre de composition (`Timeline de composition`, `Enregistrer` désactivé, `▶ Rendre la vidéo` désactivé, `Enregistré`, `Médias` / `Séquences` / `Inspecteur`), aperçu encadré avec transport, règle `00:00.000` → `00:15.000`, gouttière de piste (`Calque 1`, menu, cadenas, œil, haut-parleur, `⋯`), quatre clips désaturés à bandeau de tête, curseur blanc à 9 s.
- **Texte & audio** : barre de composition propre à la vue (`Annuler`, `Rétablir`, `Enregistrer` désactivés, `▶ Rendre la vidéo` actif, `Enregistré`), panneau `SCRIPT SOURCE` avec l’éditeur, `Passages`, `＋ Passage`, le passage de fixture et ses puces ; `INSPECTEUR` replié ; `PARTITION TEMPORELLE` sur 10 s (`0s` à gauche, `5s` au milieu, `10s` hors cadre), clip de passage 2.5–4 s, narration 0–5 s, sous-titre 1.5–5 s, texte graphique 2.5–4 s, curseur unifié.

La rangée `Texte · narration` est volontairement laissée telle quelle : dans le code, le clip de narration commence à 0 s et recouvre le libellé de rangée. La maquette reproduit cette occlusion au lieu d’inventer un décalage.

## Écarts visuels intentionnels

Ils sont listés et chiffrés dans l’[inventaire, §8](INVENTORY.md#8-revue-des-maquettes-générées--code-et-capture-de-référence) : onglets à soulignement au lieu de pilules, bandeaux d’en-tête `#303030`, clips désaturés à bandeau de tête, curseur blanc unique, en-têtes de section en texte clair, progression turquoise, bas de panneaux aligné. Aucun de ces choix ne change un libellé, un contrôle, un état ou une action.

## Typographie — validation requise avant tout fichier de police

La maquette est rendue avec **Segoe UI** (Windows) et **Consolas** pour les timecodes, uniquement pour produire une image fidèle en géométrie. La police cible proposée pour l’implémentation est **Inter** (SIL Open Font License 1.1, provenance `https://github.com/rsms/inter`), chargée via `FontDefinitions` avec repli sur Segoe UI puis sur les polices egui.

**Aucun fichier de police n’est commité dans cette vague.** Conformément à la consigne, `assets/fonts/InterVariable.ttf` ne sera ajouté qu’après validation explicite de l’utilisateur ; en attendant, le rendu utilise Segoe UI, dont la licence est liée à Windows et n’autorise pas la redistribution dans le dépôt.

## Périmètre de fichiers

Fichiers autorisés : `editing_studio_theme.rs` (propriétaire unique des jetons), `editing_studio_ui.rs`, `editing_studio_editor_ui.rs`, `editing_studio_composition_ui.rs`, `editing_studio_text_audio_ui.rs`, `editing_studio_design_ui.rs`. Sont interdits sans approbation : `src/ui_theme.rs`, toute autre page, `src/editing_studio/`, la base SQLite, les schémas, le lecteur et la WebView, les assets.

La barre d’outils visible de la timeline appartient à `editing_studio_rush_ui.rs::toolbar`, hors périmètre. L’option B de l’[inventaire, §7](INVENTORY.md#7-écart-de-périmètre-de-fichiers--à-trancher) est appliquée : elle conserve ses couleurs actuelles et documente l’écart comme résiduel. L’option A (extension du périmètre pour consommer les mêmes jetons) reste soumise à l’accord de l’utilisateur.

## État

Étape franchie : inventaire, maquettes et spécifications. L’implémentation Rust, les captures de non-régression et la revue de fidélité suivent, dans cet ordre, sans modifier de test existant.
