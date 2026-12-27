# Matrice de couverture agent — Desktop Track Content

Cette matrice inventorie les écrans, panneaux et actions du logiciel Desktop et
indique, pour chacun, la commande CLI (`agent_cli`) ou la commande live
(`desktop command`) exacte qui le pilote. Elle clôt les lots 1 à 4 : tout ce qui
est listé ici est exécutable par un agent local sans clic.

Deux catégories seulement restent hors pilotage, volontairement ; elles sont
détaillées en fin de document.

## 0. Synthèse SSOT & Clôture Lots C1–C4 (`agent index`)

- **Compteurs vérifiés (`agent index`) :** `wired_live: 33`, `unwired_live: 0`, `by_surface.cli >= 195`, `by_surface.skill >= 25`, `total >= 305` (verrouillés en CI par `agent_full_coverage_contract` et `agent_registry_integrity_and_zero_egui_leak`).
- **Découverte & suggestions :** `agent index`, `agent search`, `agent suggest`, `agent history` (branchés en temps réel dans UI v2 via `CommandPaletteModal.svelte` et `AgentRegistrySuggestionsBar.svelte`).
- **Observabilité :** `desktop inspect --depth summary|full`, `desktop.ui_state.sync`, `settings show`.
- **Parité CLI C3 :** `projects archive/unarchive`, `settings update`, 9 opérations `editing-studio motion *` (`scene-export`, `scene-apply`, `bake-audio-reactive`, `camera-25d`, `import-svg`, `combine-graphics`, `align-clips`, `upsert-transform-group`, `batch-keyframes`), 5 opérations `editing-studio audio *` (`duck`, `results`, `review-result`, `track-flags`, `clip-update`).
- **Acquittement UI v2 réel :** `UiDecision::Deferred` + `agent.live.ack` + `agentControlHandler.ts`.
- **Durcissement OSR & purge `egui` :** validation canonique via `offscreen_renderer_contract::validate_offscreen_renderer_url_for_project`, 0 fuite `egui` / `wants_keyboard_input`.
- **Frontières d'autorité humaine (`HUMAN_GATE_REQUIRED`) :** conservées intactes (§11).

## 1. Coque, navigation et préférences

| Surface Desktop | Commande |
|---|---|
| Aller à un écran (Accueil, Sites, Navigateur, Scripts, Réglages, Studio, Motion, Production, Projets, Import, Dossier, médias du projet, outils) | `desktop command` → `{"action":"navigate","destination":"…"}` |
| Choisir le projet actif | `desktop command` → `{"action":"select_project","project_id":"…"}` puis `projects show <project-id>` |
| Ouvrir/fermer un onglet du panneau de travail | `desktop command` → `work_panel_control {action:"close_tab"}` |
| Apparence, densité, restauration des onglets, disposition des panneaux, override compact | `desktop command` → `shell_preferences {preferences:{…}}` ; lecture dans `state.shell_preferences` |
| État complet de la fenêtre | `desktop status`, ou `desktop command` → `{"action":"snapshot"}` |

## 2. Dossier du projet (`work_panel_dossier_ui`)

| Action | Commande |
|---|---|
| Lister les dossiers canoniques | `dossiers list` |
| Lire un dossier (`Info.md`, `plan.md`, `Prompts.md`, `users.md`, `prompt:<fichier>`) | `dossiers show <folder-id>` |
| Prévisualiser une création de dossier | `dossiers preview-create <project-id>` |
| Ouvrir le Dossier du projet actif dans le dock | `desktop command` → `work_panel_control {action:"open_dossier"}` |
| Sélectionner un document du dossier ouvert | `work_panel_control {action:"select_document","active_document":"plan.md"}` |
| Prévisualiser/import documentaire | `dossiers import-preview` ; l’import vers le registre canonique est refusé (pas de seconde copie) |
| Écrire `users.md` | **Exclu** — voir §11.2 |

## 3. Studio — entrée et panneaux

| Surface | Commande |
|---|---|
| Révéler une vue Studio | `desktop command` → `studio_reveal {project_id, view}` |
| Panneau de composition, outil Rythme, visibilité des vues, colonnes du plateau Design | `desktop command` → `studio_panels {…}` |
| Chronologies : lister, montrer, créer, renommer, dupliquer, définir la principale, supprimer | `editing-studio timeline list/show/create/rename/duplicate/delete` et `desktop command` → `studio_chronology` |
| Timeline live (sélection, curseur, zoom, magnétisme, zone de travail) | `desktop command` → `studio_timeline` |
| Actions timeline (undo, play, coupe, copie, collage, groupe, suppression relative, pas image/seconde, bornes) | `desktop command` → `studio_timeline_action` |
| Édition d’une composition (clips, pistes, keyframes, séquences, effets, gabarits, titres, audio) | `editing-studio timeline edit <request.json>`, `timeline sequence`, `template apply`, `quiz apply` |
| Insertion de médias, import d’asset, remplacement d’asset manquant, suppression, transfert de piste | `editing-studio timeline insert-media/import-asset/replace-missing-asset/remove-asset/transfer-track` |
| Candidats de coupe visuels | `editing-studio timeline cut-candidates <request.json>` |

## 4. Studio — audio, voix et résultats

| Surface | Commande |
|---|---|
| Edge TTS : ouvrir, générer, valider, insérer, fermer | `desktop command` → `studio_audio_tts {operation:{action:"open"|"generate"|"approve"|"insert"|"close"}}` |
| Google Gemini : ouvrir le panneau, générer (essai ou narration), valider, insérer, réinitialiser | `studio_audio_tts` → `open_gemini`, `generate_gemini` (exige `authorization:"demande-explicite"`), `approve_gemini`, `insert_gemini`, `reset_gemini` ; état dans `state.studio.audio_gemini` |
| Régénérer une prise candidate de voiceover | `studio_audio_tts` → `regenerate_candidate {clip_id, text?, edge_rate?}` |
| Rafraîchir les résultats audio du projet | `studio_audio_tts` → `refresh_project_results` |
| Valider/rejeter un résultat audio du projet | `studio_audio_tts` → `review_project_result {request_id, composition_id, review_status}` ; liste dans `state.studio.project_audio_results` |
| Analyse des silences (analyser, cocher, appliquer, annuler) | `desktop command` → `studio_silence_control` |
| Classification parole (analyser, catégoriser, appliquer, réinitialiser) | `desktop command` → `studio_speech_control` |

## 5. Studio — skills

| Surface | Commande |
|---|---|
| Lister le catalogue (3 sections) | `editing-studio skills list [text_motion|video_montage|audio]` |
| Lire une fiche | `editing-studio skills show <section> <skill-id>` |
| Générer le prompt contextuel d’une carte | `editing-studio skills render-prompt <request.json>` |
| Créer/modifier/supprimer (corbeille)/restaurer | `editing-studio skills edit <request.json>` (`create`, `update`, `soft_delete`, `restore`, `restore_all`) |
| Suppression définitive | `editing-studio skills delete <section> <skill-id> --confirm` (dry-run sans `--confirm`) |
| Mêmes actions sur la fenêtre ouverte | `desktop command` → `studio_skills_control {operation:{action:…}}` ; état dans `state.studio.skills` |
| Ouvrir/fermer un guide de skill | `studio_skills_control` → `open_guide` / `close_guide` |

## 6. Studio — CapCut

| Surface | Commande |
|---|---|
| Précontrôle en lecture seule du brouillon lié | `desktop command` → `studio_capcut_control {operation:{action:"run_preflight"}}` |
| Import des sous-titres du reçu prêt dans la timeline native (annulable Ctrl+Z) | `studio_capcut_control` → `import_captions` |
| Relancer la lecture d’un résultat de conversion | `studio_capcut_control` → `retry_conversion` |
| Ouvrir/fermer la vue Templates & transitions CapCut | `studio_capcut_control` → `set_transition_workspace {open}` |
| Audit, coupe prévisualisée, plan de transitions | `capcut audit`, `capcut cut-preview`, `capcut transitions-plan` |
| État du panneau | `state.studio.capcut_caption` |
| Écriture réelle dans le brouillon CapCut (`plan/apply`, `SetWriteConfirmed`) | **Exclu** — voir §11.2 |

## 7. Studio — Design, revues et comparaison

| Surface | Commande |
|---|---|
| Plateau Design : dépôt, commentaires, révisions, correction | `editing-studio design board/plan/present/comments/events`, `design corrections next/acknowledge/renew/release` |
| Synchronisation Design → Composition | `editing-studio design sync-composition <request.json>` |
| Revue Comparaison, Vidéo et transport Design | `desktop command` → `studio_review_control` |
| Rendu complet et sous-rendu de zone de travail | `desktop command` → `studio_render_control` ; état dans `studio.composition_render` / `studio.subrender_preview` |
| Captures vidéo éphémères (sélection, mode, extraction, navigation, purge) | `desktop command` → `studio_video_capture_control` |
| Visuels du script : sélection, rechargement, brouillon | `desktop command` → `studio_script_visuals_control` ; import/édition/transfert : `editing-studio script-visuals …` |
| Quiz et titres natifs | `editing-studio quiz apply <request.json>` |
| Récap/teaser | `editing-studio recap plan|generate <request.json>` |
| Rythme — assemblage B-roll | `desktop command` → `studio_assemble_broll` |
| Code & Artefacts | `editing-studio code-artefacts scan/classify/purge` |
| Prévisualisation de composition / propositions | `studio_preview`, `studio_proposal_preview` |
| Approbation finale de planche Design et résolution de commentaires | **Exclu** — voir §11.2 |

## 8. Navigateur CEF intégré

| Surface | Commande |
|---|---|
| Naviguer, naviguer dans une session, mode contrôlé | `desktop command` → `browser_navigate`, `browser_navigate_in_session`, `browser_mode` |
| Nouvel onglet, activer, fermer | `desktop command` → `browser_control {operation:{action:"new_tab"|"activate_tab"|"close_tab"}}` |
| Retour, avancer, recharger | `browser_control` → `navigation {direction}` |
| Focus de la barre d’adresse | `browser_control` → `focus_address` |
| Sessions : créer, renommer, changer | `browser_control` → `create_session`, `rename_session`, `switch_session` |
| Dossier de favori `Contenu du site` | `browser_control` → `ensure_bookmark_folder {request_id}` (session par défaut, `chrome://bookmarks/`) |
| Onglets, sessions et disponibilité | `state.browser` (`pages`, `sessions`, `controls_ready`, `navigation_ready`) |
| Sites : catalogue, ouverture, précontrôle, soumission, suivi | `sites open/catalog/runtime/preflight/submit/task/pause/resume/cancel` |

## 9. Scripts, agents et outils

| Surface | Commande |
|---|---|
| Catalogue des modules et préconditions | `tools`, `tool <module-id>`, `agent capabilities [module-id]` |
| Schémas JSON et raccourcis clavier | `agent schema list`, `agent schema show <id>`, `agent shortcuts` |
| Scripts agents : lister, historique, planifier, lancer, suivre, annuler | `scripts list/history/plan/run/show/cancel` |
| Plans et tâches multi-agents | `validate`, `create`, `run-checks`, `next-task`, `task-claim release`, `submit-task` |
| Opérations, artefacts et pages d’historique | `operations`, `artifacts`, `operations page/show`, `artifacts page/text/export` |
| Scripts et rendus protégés (write/render) | **Exclu sans approbation Desktop** — voir §11.2 |

## 10. Médias, projets et imports

| Surface | Commande |
|---|---|
| Projets : contexte, liste, détail, synchronisation, création | `agent context`, `projects list/show/sync/sync-apply`, `projects preview-create`, `projects create --confirm` |
| Médias : liste, recherche, validation, enregistrement | `media list/search/validate/save` |
| Import D1 | `import-d1-preview`, puis `import-d1-apply … --confirm` |
| Import navigateur | `browser-export-preview` (lecture seule) |
| Captures CapCut/vectorisation | `captures sources/list/extract/purge/preflight`, `vectorize sources` |
| Aperçu de média ou d’artefact dans le viewer | `work_panel_control` → `open_media`, `open_artifact_preview`, `close_media` |

## 11. Exclusions volontaires

### 11.1 État UX éphémère purement visuel

Ces comportements ne changent aucun état métier et n’ont donc pas de commande :

- fermeture d’une modale ou d’un menu contextuel par `Échap` ;
- glissement de redimensionnement des splitters de panneaux (la valeur utile se
  règle par `shell_preferences` ou `studio_panels`) ;
- activation du premier résultat d’une recherche focalisée au clavier.

### 11.2 Frontières d’approbation et d’autorité humaine

Décisions humaines, jamais automatisées (`memory/agents/02-budget-automatisation.md`) :

- approbation finale d’une planche Design et résolution des commentaires de revue
  humaine (`approve_design_board_async`), réservées au Studio ;
- écriture réelle dans le brouillon CapCut externe
  (`capcut.caption-conversion-apply`, `SetWriteConfirmed`) : le précontrôle et
  l’import natif restent accessibles, l’écriture non ;
- exécution d’un script classé *write*/*render* sans reçu d’approbation Desktop ;
- rédaction des notes personnelles `users.md`, réservée à l’humain sans
  reformulation par l’agent.

## 12. Vérification du contrat

- `desktop capabilities` publie les actions `studio_skills_control`,
  `studio_capcut_control`, `browser_control` et les blocs `studio.audio_gemini`,
  `studio.skills`, `studio.capcut_caption`, `studio.project_audio_results`,
  `browser`.
- `agent schema show desktop-command.v1`, `skills-edit-request.v1` et
  `skills-render-prompt.v1` donnent les contrats fermés correspondants.
- Les tests `agent_runtime::tests::lot4_*` vérifient la parité schéma/contrat et
  le rejet des valeurs non sûres.
