# Pipeline canonique « Script long → Vidéo maîtrisée »

Consigne transversale permanente pour tout agent chargé de transformer un script vidéo en montage réel dans Track Content. Elle relie les règles éditoriales ([03 — Vidéo et médias](./03-video-capcut-medias.md), [10 — Recherche de médias](./10-recherche-medias-broll.md), [11 — Motion design](./11-motion-design.md), [12 — Échelle créative](./12-echelle-creative-agents.md)) aux garde-fous exécutoires du logiciel.

## Les 7 étapes obligatoires (ordre strict)

1. **Audit éditorial et oralité du script**
   - Vérifier les faits, dater/attribuer les sources (`search-web-factcheck-press`), éliminer le style écrit lourd à l’oral et mesurer le débit réel (~135–145 mots/min).
2. **Verrouiller le *radio cut* (voix off validée + SRT)**
   - Générer/valider la voix complète avant toute recherche visuelle. Aucune durée n’est devinée : importer la voix off et le SRT via `editing-studio pipeline radio-cut <request.json> [--dry-run]` afin de créer/mettre à jour la chronologie, initialiser les passages `script-visuals` alignés et détecter les beats dépassant `max_beat_sec`.
3. **Étude visuelle du script (découpage en beats de 3 à 6 secondes)**
   - Ne jamais laisser des répliques de 15 à 40 secondes devenir un seul plan. Lancer d’abord `editing-studio pipeline auto-beats <request.json> [--dry-run]` (découpe sur la ponctuation et les pauses de la voix ; il ne choisit pas les images), puis affiner si besoin via `editing-studio script-visuals edit` (`split_passage_into_beats` + `set_passage_visual_spec`) en **beats visuels** courts portant chacun :
     - `act_id` / `act_label` (découpage par acte sur format long),
     - `visual_role` (`a_roll`, `broll_action`, `archive_proof`, `schema_motion`, `flow_illustration`, `kinetic_typography`, `breathing`),
     - `target_medium` (`video_clip`, `local_image`, `motion_graphic`, `flow_image`, `text_graphic`, `audio_only`),
     - `recommended_skill` et `visual_brief` (*action + sujet + cadrage + ambiance*),
     - `contract`, obligatoire : ce que la phrase montre. **Ce qui est dit est ce qui est montré.** Champs et exemples : skill `visual_production_director`, Phase 1.
   - `editing-studio voice-image check <project-id>` doit passer avant toute recherche de média. Rust refuse sinon les étapes 09, 11, 12, 15 et 19, même sur un plan déjà lancé. Il refuse aussi la voix non déclarée (trou de plus de 4 s) et une image unique de plus de 20 s.
4. **Routage multi-matières & acquisition vérifiée (nouvelle recherche = autre chronologie)**
   - **Règle d’isolation par chronologie :** chaque nouvelle recherche visuelle doit être importée et présentée dans **une autre chronologie** (`--composition-id <id>` ou `--new-chronology` sur `editing-studio script-visuals import`), jamais mélangée dans le document Visuels d’une recherche antérieure.
   - Exécuter le routage et les recherches sans clé en parallèle borné : `node tools/script-visuals-orchestrator.mjs execute-route --show-json <show.json> --folder-id <folderId> [--act <acte>] [--download] --output <execution.json> --manifest-out <acq.json>` (ou générer le plan seul via `plan-route`).
   - Traiter la file `pending_cef_or_studio_beats` retournée par `execute-route` avec le skill adapté :
     - B-roll d’action → `search-stock-video-public` (`sites` Pixabay ou CEF `broll-search`/`broll-collect`)
     - Illustrations impossibles à filmer → `google-flow-images` dans CEF (`flow-batch-plan --from-routing` → génération CEF → `flow-collect`)
     - Schémas, frises, compteurs, SVG → `editing-studio motion` (Niveau 2/3)
   - Ingérer et dédupliquer (`image-phash` + SHA-256) via `node tools/script-visuals-orchestrator.mjs ingest-acquired`.
5. **Porte logicielle obligatoire : zéro image fixe & contrôle qualité (`pipeline status` / `animate-stills` / `script-visuals check`)**
   - **Règle stricte zéro image fixe :** aucune image (`ImageClip`) ne doit rester statique sur la timeline. Toute image doit recevoir une animation réelle (keyframes de position/échelle/rotation/opacité, transition ou couche `GraphicClip`/`TextClip` animée simultanée) et respecter le plafond d’exposition de 4 à 6 s sans coupe ni transformation.
   - Diagnostiquer en un appel via `editing-studio pipeline status <project-id> [--composition-id <id>] [--act <acte>]`.
   - Auto-animer atomiquement les images fixes en lot (5 presets variés, un seul point d’annulation) via `editing-studio pipeline animate-stills <request.json> [--dry-run]`.
   - Exécuter `editing-studio script-visuals check <project-id> --act <acte>` : **0 erreur bloquante** (`MEDIA_LOOP_OVER_LIMIT`, `STATIC_IMAGE_FORBIDDEN`, `LOW_VISUAL_DIVERSITY`, `GHOST_DELIVERY`, `MEDIUM_STRATEGY_VIOLATION`, `UNCOVERED_VOICE_GAPS`, `VOICE_SYNC_MISSING`). `transfer-all --confirm` bloque automatiquement tant que `check` échoue.
6. **Transfert timeline + habillage typographique & sonore**
   - Transférer vers la `Composition` (`script-visuals transfer-all --confirm`), animer via `editing-studio pipeline animate-stills`, ajouter les couches motion/texte, appliquer ducking musique + fondus + accents SFX procéduraux CC0 en une transaction via `editing-studio pipeline sound-design <request.json> [--dry-run]`, puis valider `editing-studio text-audio check <project-id> <composition-id>`.
7. **Pilote Acte 1 & porte finale unifiée**
   - Sur un format long, ne jamais fabriquer 15–25 minutes à l’aveugle.
   - Exécuter `editing-studio pipeline pilot-review <project-id> <composition-id> [--act <acte>]` (planche-contact PNG déterministe + audits `script-visuals`, `text-audio` et rétention en un appel) puis inspecter la planche générée.
   - Exécuter `editing-studio voice-image look <project-id>` : un regard sans le texte doit reconnaître à l’écran ce que la voix dit.
   - Rendre au besoin l’Acte 1 en `240p` ou `360p` (60 i/s) via `editing-studio timeline preview <request.json>`, faire valider la direction, dérouler les actes suivants et clore par `editing-studio pipeline delivery-gate <project-id> <composition-id> --enforce` avant le master 1080p 60 i/s.
