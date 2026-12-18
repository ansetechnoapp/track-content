# Protocole Agent-First : Loi « Studio-First », Recherche de Skills & Apprentissage Continu

Date : 2026-12-13  
Statut : **Référence canonique pour tous les agents (Architecture, Montage, Audio, Visuels, Audit)**

---

## 1. Les 3 Lois Non Négociables

### Loi 1 — Zéro Livrable Hors Timeline (« Studio-First »)
Tout travail produit par un agent (script, voix off, nettoyage de silences, musique, SFX, B-roll, motion 2.5D, sous-titres, miniature) **doit être matérialisé dans la `Composition` active de Track Content Desktop** (SQLite + notification WebSocket vers UI v2) dès que le livrable existe.
- Un simple fichier posé sur disque ou un résumé dans le chat **ne compte jamais comme un livrable terminé**.
- L'utilisateur doit pouvoir immédiatement, dans le Studio :
  - lire la timeline (voix + visuels),
  - couper, supprimer, déplacer ou masquer une piste / un clip,
  - laisser des commentaires horodatés (`editing-studio comments` / Vue Lecteur & Revue) sur un passage précis.
- Pour toute alternative (ex. test de voix Gemini 3.8 vs Edge TTS, variante B-roll ou rythme), poser l'alternative en **prise candidate ou piste dédiée masquée/mutée** afin de ne jamais détruire le travail en cours.

### Loi 2 — Recherche Obligatoire de Skills avant toute Action (« Skill-First »)
Aucun agent n'est autorisé à deviner une commande CLI ni à improviser une procédure technique. Avant d'exécuter une étape :
1. Lire le Colis de Mission : `track-content-desktop active-planner next --project-id <project-id>` (`effectiveSkill`, `globalSkillHints`, `allowedCommands`, `autoChecks`).
2. Consulter les Skills Outils Globaux de la section concernée :
   - `track-content-desktop editing-studio skills list [text_motion|video_montage|audio]`
   - `track-content-desktop editing-studio skills show <section> <skill-id>`
3. En cas de doute sur une commande ou un schéma JSON :
   - `track-content-desktop agent search "<intention>" --limit 8`
   - `track-content-desktop agent schema <schema-id>`
4. Vérifier l'état live réel si l'application tourne (`desktop inspect --depth summary`) ou l'état de la composition (`editing-studio timeline list/show`, `text-audio show`).

### Loi 3 — Amélioration Continue des Skills (Boucle d'Apprentissage 3 Niveaux)
Chaque cas limite rencontré, chaque échec d'`autoCheck` Rust et chaque commentaire humain horodaté doit enrichir la mémoire exécutable du logiciel selon sa portée :
1. **Niveau 2 — Skill Projet (`active-planner project-skills upsert`) :** règle propre à l'épisode en cours (ex. prononciation d'un acronyme, palette d'un sujet, correction issue d'un commentaire utilisateur).
2. **Niveau 1 — Skill Chaîne (`active-planner project-skills promote` ou `niche-forge skills upsert`) :** habitude éditoriale ou technique valable pour toutes les futures vidéos de cette chaîne (auto-synchronisée dans `ChannelDna`).
3. **Niveau 0 — Skill Global Studio (`editing-studio skills edit`) :** meilleure pratique outil valable pour toutes les chaînes (ex. procédure exacte de création de timeline, d'import Voice Studio V1 et de présentation pour revue horodatée).

---

## 2. Matrice des Cas de Figure & Conduite à Tenir (Tous Scénarios)

| Cas de figure | Symptôme / Déclencheur | Action déterministe exigée de l'agent |
| :--- | :--- | :--- |
| **1. Aucune composition sur le projet** | `editing-studio timeline list <id>` retourne `[]` | Créer immédiatement la composition 16:9 (`editing-studio timeline create`) avant toute insertion audio/script/visuel. |
| **2. Conflit de révision (`STALE_REVISION`)** | L'utilisateur a modifié/supprimé/masqué une piste dans l'UI pendant que l'agent préparait un edit | Relire `editing-studio timeline show` / `text-audio show`, respecter les suppressions ou pistes verrouillées (`track.locked`), recalculer sur la nouvelle `revision` et ne jamais écraser le geste humain. |
| **3. Commentaire humain horodaté reçu** | Commentaire dans `editing-studio comments` ou décision ◆ | Convertir le commentaire en tâche chirurgicale sur le timecode exact, appliquer la retouche, rouvrir l'étape concernée si déjà `done` (`active-planner reopen-step`), et capturer une règle durable en Skill Projet si récurrent. |
| **4. Quota Gemini TTS (HTTP 429) ou absence d'autorisation** | `editing-studio audio voice generate` limité ou sans `userAuthorization` | Utiliser le mode macro-blocs Free Tier Quota-Safe si autorisé par l'humain, sinon basculer proprement sur Edge TTS local illimité (hors voix interdites) et poser le résultat sur la timeline. |
| **5. Piste audio hors cible LUFS ou silences > 400 ms** | `target_lufs_range` ou mesure `silencedetect` échoue | Ré-appliquer nettoyage silences (`<= 400 ms`, respirations `280–360 ms`) + normalisation EBU R128 2 passes (`-14.0 LUFS`, `TP <= -1.5 dBTP`), ré-importer l'asset mis à jour dans la timeline. |
| **6. Plan statique > 4,0 s ou chevauchement de clips** | `max_static_span_sec` ou `zero_clip_overlap` échoue | Insérer coupe / B-roll / mouvement caméra 2.5D / animation motion, jamais de diaporama fixe (conformité monétisation YouTube). |
| **7. Outil ou capacité manquante dans le Studio** | Impossible de reproduire un effet de référence proprement | Ne pas bricoler la base SQLite ; enregistrer un manque dans le Capability Lab (`benchmark gaps upsert`) pour prioriser l'évolution logicielle. |
| **8. Compte verrouillé par PIN** | Erreur `account_locked` | Arrêter proprement et demander le déverrouillage humain sans contourner la sécurité. |

---

## 3. Lois QRM — Anti-Slop YPP, Revue Configurable & Post-Mortem Continu

1. **Auto-audit silencieux Hook `0–30 s` obligatoire** avant assemblage complet (non bloquant humain) : `preview capture --contact-sheet`, `editing-studio retention audit`, `editing-studio copyright audit`.
2. **Respect strict de `reviewPolicy`** (`every_5min` / `custom_interval` / `full_auto_end_review` + `fullAutoKeepInitialAngleGate`) sans jamais contourner les `autoChecks` QG1/QRM1.
3. **Conversion systématique des remarques horodatées en lot** via `active-planner apply-review-batch` (`timeline_fix` / `project_skill` / `niche_skill` / `software_gap`).
4. **Intégration affiliation / sponsoring** uniquement si activée dans `monetizationPlan` (`t >= 45 s`, jamais dans le Hook `0–30 s`, divulgation obligatoire).
5. **Post-mortem obligatoire** `episode_postmortem_skill_upgrade` avant export final (`skill_postmortem_evolution`).
