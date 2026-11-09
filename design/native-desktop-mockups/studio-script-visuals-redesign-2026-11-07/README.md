# Refonte de l'écran « Visuels du script » — Comparaison visuelle des Styles 1 et 2

**Date :** 7 novembre 2026  
**Périmètre :** Vue `EditingStudioView::ScriptVisuals` (`native/track-content-desktop/src/app/editing_studio_script_visuals_ui.rs` & `editing_studio_editor_ui.rs`)  
**Générateur déterministe :** [`render-mockups.mjs`](render-mockups.mjs)

## 1. Problèmes constatés sur l'interface actuelle (V1 du 4 novembre)

1. **Exclusion de la barre supérieure unifiée du Studio** (`editing_studio_editor_ui.rs`, L215–237) : affiche un bandeau d'en-tête gris supplémentaire (`render_header`) et un message permanent *« Faites défiler vers le bas pour accéder au reste de la vue »*.
2. **État vide intimidant et abstrait** : occupe un quart de l'écran en haut à gauche avec un vocabulaire technique (*« Créer le document indépendant »*, *« aucun repère tant que le document est vide »* répété 4 fois) et laisse 75 % de vide noir.
3. **Fragmentation en 3 sous-onglets exclusifs (`Script` | `Recherche` | `Timeline dédiée`)** : empêche de voir simultanément le passage du script, le visuel candidat et sa position dans la timeline dédiée.
4. **Surcharge de champs techniques visibles d'un bloc** : SHA-256, révisions, provenance et détails de reçus côtoient les actions créatives principales au même niveau hiérarchique.

## 2. Maquettes proposées (1920 × 1028)

- **État d'accueil (commun aux deux styles) :** [`mockup/00-etat-vide-accueillant-1920x1028.png`](mockup/00-etat-vide-accueillant-1920x1028.png)
- **Style 1 — Établi Studio NLE (3 colonnes + Timeline dédiée en bas) :** [`mockup/01-style1-etabli-nle-3colonnes-1920x1028.png`](mockup/01-style1-etabli-nle-3colonnes-1920x1028.png)
- **Style 2 — Storyboard Côte à Côte (Passages à gauche ↔ Visuels en face à droite + Inspecteur latéral + Timeline en bas) :** [`mockup/02-style2-storyboard-cote-a-cote-1920x1028.png`](mockup/02-style2-storyboard-cote-a-cote-1920x1028.png)

## 3. Statut

En attente du choix de style par l'utilisateur avant spécification détaillée d'implémentation Rust/egui et codage.
