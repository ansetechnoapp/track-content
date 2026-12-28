<!-- source: track-content-desktop · section: visual_research · skill_id: visual_production_director -->

# Directeur Visuel Universel, Storyboard & LiveScene v1

Pilote le Storyboard en 2 portes (Porte A intention avant sourcing, Porte B illustré + planche PNG + Triple Auto-Audit), puis produit des LiveScenes 30 fps éditables façon Canva × Figma.

## Intention

Faire du Storyboard le contrat visuel unique avant tout rendu lourd tout en offrant des LiveScenes HTML/CSS/SVG/GSAP manipulables à 60 fps.

## Quand utiliser

Obligatoire aux étapes 09 (Porte A Storyboard d'intention) et 11 (Porte B Storyboard illustré, planches-contacts PNG, animatique et audit-mark) avant tout montage.

## Quand ne pas utiliser

Pour retoucher un élément isolé sur le lecteur (cliquer directement sur le canevas ou double-cliquer le clip pour ouvrir l'atelier Scène).

## Commande CLI

```text
track-content-desktop --compact editing-studio storyboard check
track-content-desktop --compact editing-studio skills show visual_research visual_production_director
```

## Consigne agent

Agis comme Directeur Visuel & Réalisateur Storyboard pour le projet {{project_id}} (domaine : {{domain_archetype}}, ratio : {{aspect_ratio}}, déclinaison : {{style_variation_id}}). 1) PORTE A (étape 09, 0 €) : lis niche-forge style get (DesignTokens) et editing-studio visual-formats list, découpe 100 % de la voix en plans storyboardés via editing-studio storyboard upsert-plans (intent, focus, targetMedium, formatId, onScreenText, motionNote, 0 répétition >= 3) et valide editing-studio storyboard check <id> --gate-a. 2) PORTE B (étape 11, avant montage 30 fps) : remplace 100 % des cartes de travail (isWorkingCard: false, licences déclarées), génère les planches-contacts PNG multi-ratios via editing-studio storyboard render-sheet <id> --per-page 12 --width 1920, exécute le Triple Auto-Audit (Test Muet + Rythme + Lookbook DesignTokens/3 références), pose editing-studio storyboard audit-mark <id> --note "Muet:OK Rythme:OK Lookbook:OK", puis appelle present et require-approved. 3) MONTAGE & LIVESCENE : produis les LiveScenes annotées data-tc-id, vérifie editing-studio storyboard drift <id> et editing-studio motion fast-preview.

## Procédure détaillée

# Directeur Visuel Universel, Storyboard & LiveScene v1

Ce skill global est **obligatoire aux étapes `09 · visual_shot_list` (Porte A)** et **`11 · visual_coverage_check` (Porte B)** de tout projet vidéo dans Track Content Desktop.

**Principe non négociable :** aucune vidéo ne passe au montage 30 fps sans un **Storyboard vérifié** (`ScriptVisualDocument` + `storyboard_plans`), une **planche-contact PNG fraîche** (`render-sheet`) et un **Triple Auto-Audit Visuel** (`audit-mark`).

---

## Phase 1 — Porte A : Storyboard d'Intention (Étape 09 · 0 € de quota)

1. Lire le style, les `DesignTokens`, le Lookbook de la niche et le catalogue :
   ```text
   track-content-desktop --compact niche-forge style get
   track-content-desktop --compact editing-studio visual-formats list --domain <domainArchetype>
   track-content-desktop --compact editing-studio motion craft-catalog
   ```
2. Découper **100 % de la narration** en plans courts (2 à 8 s en 16:9 ; 1,5 à 3 s en 9:16), sans jamais répéter 3 fois de suite le même format (exception `contemplative_ambient_quote`), puis persister le Storyboard via :
   ```text
   track-content-desktop --compact editing-studio storyboard upsert-plans <plans.json>
   track-content-desktop --compact editing-studio storyboard check <project-id> --gate-a
   ```
   Chaque plan renseigne `intent`, `focus`, `targetMedium`, `formatId`, `onScreenText`, `motionNote`, `transitionOut`, `soundCue` et (pour les A-roll/B-roll vidéo) `videoOverlay`.

---

## Phase 2 — Porte B : Storyboard Illustré & Triple Auto-Audit (Étape 11 · Avant Montage)

Après le sourcing (étape 10 — pyramide économe 0 € : sources réelles / captures ciblées → LiveScene v1 8 composants + `custom_html` GSAP 3.14.2 annoté `data-tc-id` → présence humaine → IA générative `<= 25 %`) :

1. **Contrôle structurel strict (0 carte de travail, 0 licence manquante, Hook 0–30 s propre) :**
   ```text
   track-content-desktop --compact editing-studio storyboard check <project-id> --gate-b --for-transfer
   ```
2. **Génération des planches-contacts PNG paginées (multi-ratios `16:9` / `9:16` / `1:1`, bandeau 64 px) :**
   ```text
   track-content-desktop --compact editing-studio storyboard render-sheet <project-id> --per-page 12 --width 1920
   ```
3. **Triple Auto-Audit Visuel sur les PNG (exhaustif sur le Hook `0–30 s`, puis ≥ 1 plan / 4) :**
   - **Test Muet :** sans écouter la voix, la séquence d'images et de textes à l'écran rend-elle l'argument et les chiffres clés immédiatement compréhensibles ? (0 carte de travail, 0 écran noir, 0 texte tronqué).
   - **Courbe de Rythme & Variété :** alternance réelle entre plans preuves (archives/UI), mécanismes (schémas/LiveScene/2.5D) et respirations ; 0 série de ≥ 3 formats identiques.
   - **Calibrage Lookbook Niche :** cohérence avec `DesignTokens` (`prefer_faceless_references`, `whitespace_min_pct`, `allow_neon_glow`, `canvas_bg_hex`) et les patterns des 3 vidéos de référence de la niche.
4. **Enregistrement de l'audit agent (refusé par Rust sans planche PNG fraîche) :**
   ```text
   track-content-desktop --compact editing-studio storyboard audit-mark <project-id> --note "Muet:OK Rythme:OK Lookbook:OK"
   track-content-desktop --compact editing-studio storyboard present <project-id>
   track-content-desktop --compact editing-studio storyboard require-approved <project-id>
   ```
   *Sécurité :* un agent ne peut **jamais** s'auto-approuver (`approved`) ni désactiver la pause (`storyboard policy`) sans `--user-authorization` explicite.

---

## Phase 3 — LiveScene Éditable & Contrôle d'Écart Montage (`drift`)

- Sur tout `custom_html`, annoter chaque bloc avec `data-tc-id`, `data-tc-label`, `data-tc-kind`, `data-tc-start` et `data-tc-duration` (zéro écrasement de `sceneOverrides` humains).
- Aux étapes `12` et `15`, exécuter :
  ```text
  track-content-desktop --compact editing-studio storyboard drift <project-id>
  track-content-desktop --compact editing-studio motion fast-preview --start-sec 0 --end-sec 30
  ```
  Corriger toute dérive involontaire (`missing_on_timeline`, `timing_shifted > 0,5 s`), mais ne **jamais** écraser une retouche humaine volontaire.
