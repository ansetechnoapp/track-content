# Pipeline canonique « Script long → Vidéo maîtrisée »

Consigne transversale permanente pour tout agent chargé de transformer un script vidéo en montage réel dans Track Content. Elle relie les règles éditoriales ([03 — Vidéo et médias](./03-video-capcut-medias.md), [10 — Recherche de médias](./10-recherche-medias-broll.md), [11 — Motion design](./11-motion-design.md), [12 — Échelle créative](./12-echelle-creative-agents.md)) aux garde-fous exécutoires du logiciel.

## Les 7 étapes obligatoires (ordre strict)

1. **Audit éditorial et oralité du script**
   - Vérifier les faits, dater/attribuer les sources (`search-web-factcheck-press`), éliminer le style écrit lourd à l’oral et mesurer le débit réel (~135–145 mots/min).
2. **Verrouiller le *radio cut* (voix off validée + SRT)**
   - Générer/valider la voix complète avant toute recherche visuelle. Aucune durée n’est devinée : les timecodes du SRT deviennent la colonne vertébrale de la composition.
3. **Étude visuelle du script (découpage en beats de 3 à 6 secondes)**
   - Ne jamais laisser des répliques de 15 à 40 secondes devenir un seul plan. Découper via `editing-studio script-visuals edit` (`split_passage_into_beats` + `set_passage_visual_spec`) en **beats visuels** courts portant chacun :
     - `act_id` / `act_label` (découpage par acte sur format long),
     - `visual_role` (`a_roll`, `broll_action`, `archive_proof`, `schema_motion`, `flow_illustration`, `kinetic_typography`, `breathing`),
     - `target_medium` (`video_clip`, `local_image`, `motion_graphic`, `flow_image`, `text_graphic`, `audio_only`),
     - `recommended_skill` et `visual_brief` (*action + sujet + cadrage + ambiance*).
4. **Routage multi-matières & acquisition vérifiée (nouvelle recherche = autre chronologie)**
   - **Règle d’isolation par chronologie :** chaque nouvelle recherche visuelle doit être importée et présentée dans **une autre chronologie** (`--composition-id <id>` ou `--new-chronology` sur `editing-studio script-visuals import`), jamais mélangée dans le document Visuels d’une recherche antérieure.
   - Générer le plan de routage : `node tools/script-visuals-orchestrator.mjs plan-route --show-json <show.json> --act <acte> --output <routing.json>`.
   - Charger le skill adapté à chaque beat (jamais 100 % Pixabay en boucle) :
     - Lieux réels / archives / cartes → `search-wikimedia-archives`, `search-internet-archive`, `search-open-museums-science`
     - B-roll d’action → `search-stock-video-public` (`sites` Pixabay ou CEF `broll-search`/`broll-collect`)
     - Schémas, frises, compteurs, SVG → `search-svg-vectors-icons` + `editing-studio motion` (Niveau 2/3)
     - Illustrations impossibles à filmer → `google-flow-images` dans CEF (`flow-batch-plan --from-routing` → génération CEF → `flow-collect`)
   - Ingérer et dédupliquer (`image-phash` + SHA-256) via `node tools/script-visuals-orchestrator.mjs ingest-acquired`.
5. **Porte logicielle obligatoire : zéro image fixe & contrôle qualité (`script-visuals check`)**
   - **Règle stricte zéro image fixe :** aucune image (`ImageClip`) ne doit rester statique sur la timeline. Toute image doit recevoir une animation réelle (keyframes de position/échelle/rotation/opacité, transition ou couche `GraphicClip`/`TextClip` animée simultanée) et respecter le plafond d’exposition de 4 à 6 s sans coupe ni transformation.
   - Exécuter `editing-studio script-visuals check <project-id> --act <acte>` : **0 erreur bloquante** (`MEDIA_LOOP_OVER_LIMIT`, `STATIC_IMAGE_FORBIDDEN`, `LOW_VISUAL_DIVERSITY`, `GHOST_DELIVERY`, `MEDIUM_STRATEGY_VIOLATION`, `UNCOVERED_VOICE_GAPS`, `VOICE_SYNC_MISSING`). `transfer-all --confirm` bloque automatiquement tant que `check` échoue.
6. **Transfert timeline + habillage typographique & sonore**
   - Transférer vers la `Composition` (`script-visuals transfer-all --confirm`), ajouter les animations/keyframes et couches motion/texte, puis valider `editing-studio text-audio check <project-id> <composition-id>`.
7. **Pilote Acte 1 par aperçu MP4 réel avant déploiement**
   - Sur un format long, ne jamais fabriquer 15–25 minutes à l’aveugle.
   - Rendre l’Acte 1 en `240p` ou `360p` (60 i/s) via `editing-studio timeline preview <request.json>` (jusqu’à 3 min par plage), inspecter le MP4 et ses frames clés, faire valider la direction sur l’Acte 1, puis dérouler les actes suivants jusqu’au master 1080p 60 i/s.
