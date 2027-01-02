# Pipeline Script → Storyboard → Vidéo (`script_to_video_pipeline`)

Guide canonique de référence : `memory/agents/13-pipeline-script-vers-video.md`.

## Les 7 portes obligatoires

1. **Voix off & carte temporelle** : verrouiller `voice_reference` et la synchronisation `text-audio check`.
2. **Porte A — Storyboard d'Intention (étape 09, 0 €)** : découper en actes/beats (2–6 s), persister les plans (`intent`, `focus`, `targetMedium`, `formatId`, `motionNote`) via `editing-studio storyboard upsert-plans <plans.json>` et passer `editing-studio storyboard check <project-id> --gate-a` (couverture voix ≥ 95 %, 0 répétition ≥ 3).
   - Avec le **contrat voix-image** de chaque phrase (détail : `visual_production_director`, Phase 1) : sans lui, la Porte A reste fermée.
3. **Routage multi-sources & Acquisition (étape 10)** : dispatcher vers stock vidéo, Wikimedia/archives, LiveScene/SVG et Google Flow CEF, geler des fichiers réels avec licences déclarées et **0 `isWorkingCard: true`**.
4. **Porte B — Storyboard Illustré, Planches PNG & Triple Auto-Audit (étape 11)** :
   - `editing-studio storyboard check <project-id> --gate-b --for-transfer` (0 erreur bloquante, Hook `0–30 s` propre),
   - `editing-studio storyboard render-sheet <project-id> --per-page 12 --width 1920` (planches 4×3 multi-ratios),
   - Inspection visuelle (Test Muet + Rythme + Lookbook niche),
   - `editing-studio storyboard audit-mark <project-id> --note "Muet:OK Rythme:OK Lookbook:OK"`,
   - `editing-studio storyboard present <project-id>` + `editing-studio storyboard require-approved <project-id>` (respecte `off | hook_only | full_board`).
5. **Transfert protégé & Animation obligatoire — Zéro image fixe (étape 12)** : le transfert bloque automatiquement toute carte de travail, remarque ouverte ou storyboard non audité. Animer chaque `ImageClip` (keyframes / Ken Burns ≤ 6 s ou calque animé).
6. **Contrôle d'écart Montage ↔ Storyboard (`drift`)** : exécuter `editing-studio storyboard drift <project-id>` aux étapes `12` et `15` (corriger les dérives involontaires, préserver les retouches humaines), et `editing-studio voice-image check|look <project-id>` : l'écran montre ce que la voix dit.
7. **Rendu progressif & Inspection** : rendre un preview borné (`240p` / `fast-preview` 0–30 s) et inspecter les frames avant l'export final 1080p.
