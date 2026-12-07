# Plan Directeur — Fiabilisation & Uniformisation des Timelines (`--ui=v2`)

Document de pilotage d'architecture pour la fiabilisation et l'uniformisation complète des timelines du Studio (`--ui=v2`) : Montage vidéo, Timeline, Comparaison, Frame Review, Texte, Audio, Visuels et Rythme.

---

## 1. Protocole Architecte Cloud ↔ Agent Local

* **Rôle Architecte (Cloud) :** diagnostic sur captures/vidéos et code source, rédaction des spécifications exhaustives `LOT-TX-SPEC.md`, audit ligne par ligne post-implémentation, correctifs ciblés `LOT-TX-AUDIT.md` et validation finale.
* **Rôle Exécuteur (Agent Local) :** implémentation stricte et littérale du fichier `LOT-TX-SPEC.md` / `LOT-TX-AUDIT.md` actif, exécution des vérifications (`pnpm check`, `pnpm build`, et `cargo check/clippy/test` si du Rust est touché), puis rédaction du rapport automatique `LOT-TX-REPORT.md` dans `native/track-content-desktop/docs/timeline-evolution/`.
* **Règle d'or :** ne jamais improviser hors périmètre, respecter strictement la parité 1:1 `egui` (`src/app/editing_studio_timeline_chassis.rs`, Option A), et respecter le budget de modularité (**< 45 Ko** par fichier UI v2, **< 200 Ko** par fichier Rust).

---

## 2. Garde-fous techniques communs (T6 → T7)

1. **Parité châssis unique `egui` (`editing_studio_timeline_chassis.rs`) :**
   * Une seule coque invariante : îlot `.studio-timeline` → barre d'onglets Chronologies (`StudioChronologiesStrip`) → barre d'outils 3 zones (`UnifiedTimelineToolbar`, 100 % icônes + infobulles) → règle `MM:SS.mmm` fixe hors scroll vertical (`UnifiedTimelineRuler`) → pistes spécialisées alignées sur `--tl-head-w` (`172 / 220 px`).
2. **Icône + infobulle instantanée :**
   * Aucun bouton-texte dans la barre d'outils timeline ; infobulles instantanées `use:tooltip` sur tous les boutons d'outils et contrôles d'en-têtes.
3. **Thèmes Sombre & Clair :**
   * Utiliser exclusivement les jetons CSS de `src/styles/tokens.css`.
4. **Budget de modularité :**
   * Aucun fichier de `resources/ui-v2/src/` ne doit dépasser **45 Ko** (`46 080` octets).
5. **Outillage frontend :**
   * `pnpm` exclusivement (`pnpm --dir native/track-content-desktop/resources/ui-v2 check` puis `build`). Toujours régénérer `resources/ui-v2/dist/index.html`.

---

## 3. Feuille de route

| Lot | Périmètre principal | Spécification / Audit | Rapport local | Statut |
| --- | --- | --- | --- | --- |
| **Lot T4** | Glisser-déposer CapCut, auto-scroll réactif en boucle, compatibilité par famille de piste, insertion libre haut/inter-pistes/bas, anti-rebond backend, propreté visuelle & extraction `TimelineTracksArea.svelte` | `LOT-T4-SPEC.md` / `LOT-T4-AUDIT.md` | `LOT-T4-REPORT.md` | **Validé** |
| **Lot T5** | Correctif sélection cassée (capture pointeur T4 + conflits Texte/Audio), surbrillance de sélection haute visibilité sur toutes les timelines, barre de chronologies visible partout (Texte, Audio, Visuels, Montage), et refonte complète de la timeline `Visuels` | `LOT-T5-SPEC.md` / `LOT-T5-AUDIT.md` | `LOT-T5-REPORT.md` | **Validé** |
| **Lot T6** | Barre d'outils unifiée 100 % icônes + infobulles instantanées (`use:tooltip`) sur toutes les timelines, 10 nouvelles icônes `Icon.svelte`, slider zoom logarithmique, unification `studio.autoSnap`, nettoyage mojibake | `LOT-T6-SPEC.md` / `LOT-T6-AUDIT.md` | `LOT-T6-REPORT.md` | **Validé (correctifs appliqués en T7)** |
| **Lot T7** | 6 correctifs post-audit T6 + Uniformisation géométrique & visuelle complète des 4 timelines (`UnifiedTimelineRuler`, `--tl-head-w` `172/220 px`, tête de lecture unique `var(--accent)`, scroll en-têtes Audio synchronisé, icônes en-têtes alignées à droite, îlots homogènes) | `LOT-T7-SPEC.md` / `LOT-T7-AUDIT.md` | `LOT-T7-REPORT.md` | **Audit livré — 4 correctifs chirurgicaux finaux** |
