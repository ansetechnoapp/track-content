<!-- source: track-content-desktop · section: visual_research · skill_id: script_to_video_pipeline -->

# Pipeline Script → Storyboard → Vidéo

Enchaîne les portes obligatoires du passage d'un script à une vidéo montée en passant par le Storyboard (Porte A intention + Porte B illustré/planche PNG/audit-mark), sans image fixe ni contournement.

## Intention

Structurer toute production en actes et plans storyboardés vérifiables (A-roll, B-roll, archives, LiveScene/SVG, Google Flow) avec auto-audit visuel sur planches-contacts avant transfert timeline.

## Quand utiliser

Dès qu'un projet possède un script narré et qu'il faut construire le storyboard, sourcer, auditer sur planche PNG, animer et monter la timeline complète.

## Quand ne pas utiliser

Ne pas utiliser pour une retouche ponctuelle d'un seul plan déjà monté (utiliser broll_insert ou punch_in_zoom).

## Commande CLI

```text
track-content-desktop --compact editing-studio storyboard check
track-content-desktop --compact editing-studio skills show visual_research script_to_video_pipeline
```

## Consigne agent

Applique le skill 'Pipeline Script → Storyboard → Vidéo' : 1) Verrouille voice_reference et découpe chaque acte en beats (2–6 s). 2) PORTE A Storyboard (étape 09) : enregistre les intentions/matières via editing-studio storyboard upsert-plans et valide editing-studio storyboard check <id> --gate-a avant tout sourcing. Chaque phrase porte un contrat voix-image (editing-studio voice-image check <id>). 3) Acquiers de vrais médias diversifiés et licenciés (0 carte de travail). 4) PORTE B Storyboard (étape 11) : génère editing-studio storyboard render-sheet <id>, exécute le Triple Auto-Audit, pose editing-studio storyboard audit-mark <id>, puis present et require-approved. 5) Transfère et anime chaque visuel (0 image fixe > 6 s), vérifie editing-studio storyboard drift <id> et inspecte un preview 240p avant le rendu final 1080p.

## Procédure détaillée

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
