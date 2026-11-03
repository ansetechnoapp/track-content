# Spécification d'implémentation — Système créatif Texte & audio

**Statut au 2 novembre 2026 : intégration UI compilée et revue sur captures synthétiques.** Le modèle créatif, les profils, le stockage A/B/C, le CLI et les deux runners préexistaient à ce lot. La capture de référence utilisateur est archivée dans [reference](reference/user-provided-concept-wide-1707x921.png), mais ne correspond pas à l'UI déclarée par le code : elle guide la finition visuelle, tandis que le plan écrit garde le script à gauche, l'aperçu partagé au centre, l'inspecteur à droite et la timeline en bas. Les baselines du 1er novembre et les [captures pré-code](postbuild-code-current-2026-11-02/wide-1920x1028/editing-studio-text-audio.png) précèdent les ajouts d'interface.

## Portée et point d'entrée

- Vue concernée : **Texte & audio** du Studio de montage, avec une composition active. Propriétaire : `src/app/editing_studio_text_audio_ui.rs` (atelier), `src/app/editing_studio_composition_ui.rs` (panneau d'aperçu partagé), `src/app/editing_studio_ui.rs` (bandeau d'actions), état dans `src/app/app_state.rs` (`EditingStudioUiState`).
- Structure conservée : script et passages à gauche, **aperçu partagé** au centre (`preview_panel`), **INSPECTEUR** à droite, **PARTITION TEMPORELLE** en bas. Aucun second lecteur, aucune timeline clonée.
- Deux ajouts : (1) une section **Système créatif** dans l'inspecteur; (2) une rangée de **trois cartes A/B/C au-dessus de la partition temporelle**, entre le séparateur redimensionnable et `timeline_panel` (point d'insertion : fin de `text_audio_workbench_ui`, avant l'appel `timeline_panel(ui, ctx, workspace, editor_ui, timeline_height)`).

## Données de branchement (existant, sous-systèmes 1 et 2)

| Donnée | Source | Notes |
| --- | --- | --- |
| Lot actif A/B/C | `StudioStore::active_proposal_set(project_id, composition_id)` (`src/editing_studio/workspace/creative_proposals.rs`) | Réglages locaux `creative-proposals:set:{set_id}` + pointeur actif. Un seul lot par composition. |
| Variante | `CreativeProposal { proposal_id, label, engine, intention, explanation, base_revision, operations, previews }` | `previews` : au plus 3 entrées `ProposalPreview { run_id, status, start_us, end_us, error }`. |
| Statut de prévisualisation | `ProposalPreviewStatus::{Pending, Rendering, Completed, Failed, EngineUnavailable}` | Écrit par le CLI pendant `propose`; le Desktop restitue. |
| Moteur | `CompositionRenderEngine::label()` → « PixiJS / WebGL 2 / WebCodecs » ou « HyperFrames » | Pastille de carte; libellé complet en info-bulle. |
| Péremption | `proposal.base_revision != composition.revision` | La carte passe à l'état périmé; aucune opération d'application n'est proposée tant que le lot est périmé (recharge ou nouveau `propose`). |
| Direction créative | `composition.text_audio.creative : CreativeDirection { intention, pack_id, constraints, cost_profile }` | Le modèle courant comprend le profil; le contrôle UI reste à intégrer. |
| Éléments de motion | `composition.text_audio.motion_elements : Vec<MotionElement>` (`MotionElementKind::{Frame, Badge, Checklist, Accent, DepthText}`) | Listés dans les groupes correspondants. |

Chargement UI proposé à l'origine : relire le lot actif selon le contexte projet/composition et rafraîchir l'affichage pendant les previews. L'implémentation actuelle a ses propres champs d'état, messages asynchrones et cycle de rafraîchissement; consulte `src/app/app_state.rs`, `src/app/editing_studio_text_audio_ui.rs` et `src/app/agent_runtime_state.rs` plutôt que de copier la stratégie de polling proposée ici.

## Comparaison avec les builds pré-code et budget de hauteur

Les captures pré-code confirment les trois colonnes et la timeline inférieure, mais ne montrent pas encore les profils ni la rangée A/B/C. Les captures après intégration sont dans [le dossier post-build](postbuild-integrated-final-2026-11-02/README.md). L'inspecteur regroupe sept sections; en compact, les onglets A/B/C montrent une carte détaillée à la fois.

Les cartes incluent maintenant l'intention, le statut, l'erreur éventuelle et les actions. Leur rangée réserve **168 pt en large** et **182 pt en compact**, plus l'écart du séparateur. Le minimum de timeline reste à 248 pt en large et passe de 216 à **160 pt** en compact. Cette hauteur garde visibles les statuts et les boutons sans recouvrir la partition; le corps et l'inspecteur conservent leur défilement.

## Section inspecteur « Système créatif »

Un point d'entrée « Système créatif » est ajouté en tête de l'inspecteur et ouvert par défaut; ses groupes internes restent repliés, sauf « Direction et intention » lorsqu'une intention existe. Les contrôles existants **Compréhension**, **Texte & mouvement**, **Son** et **Revue** restent accessibles sans être copiés dans les groupes. Contenu :

1. **Profils de coût** — trois boutons segmentés à sélection unique : « Léger », « Équilibré », « Cinématique ». Par défaut « Équilibré ». Le modèle courant persiste `CreativeDirection.cost_profile` : Léger limite le petit côté du preview à 360 px, Équilibré à 450 px et Cinématique à 540 px, avec un budget motion adapté. Le choix crée une nouvelle révision; les propositions basées sur l'ancienne révision deviennent périmées. Le contrôle ne lance pas un rendu à lui seul.
2. **Sept groupes repliables, fermés par défaut** (sauf « Direction et intention », ouvert quand une direction existe) :
   - « Direction et intention » — intention, pack actuellement associé, contraintes éditoriales; « Exemples et références » lit les packs et démonstrations synthétiques uniquement lorsque cette divulgation est ouverte.
   - « Typographie et hiérarchie » — rôle, famille, taille, graisse et alignement des clips texte (`TextClip`).
   - « Apparition, sortie et transitions » — recettes existantes (`fade`, `slide`, `group_reveal`, `word_reveal`, `word_emphasis`, `frame_reveal`), images clés et décorations typographiques.
   - « Cadres, badges et checklists » — éléments `Frame`, `Badge`, `Checklist` ancrés et cadres des traitements de texte.
   - « Texte 2D et profondeur typographique » — éléments `DepthText` : perspective, rotations spatiales et extrusion visuelle. V1 sans éditeur de maillage.
   - « Motion design et composants HyperFrames » — éléments `Accent`, moteur sélectionné et état de disponibilité/capacités.
   - « Synchronisation voix, musique et effets » — clips audio, ancrages (`AudioAnchor`) et ducking associé.
3. Les groupes présentent les éléments déjà présents dans la composition. Les commandes d'édition restent dans **Texte & mouvement** et **Son**, sans être dupliquées; aucun HTML/JavaScript arbitraire ni contrôle inactif n'est affiché.

## Rangée de cartes A/B/C au-dessus de la partition

En-tête de rangée (gauche → droite) :

- Titre « PROPOSITIONS CRÉATIVES » (style des titres de panneau, accent).
- Contexte : `lot {set_id} · révision de base {base_revision}` (petit, muet).
- À droite : bouton « Comparer » (actif si ≥ 2 prévisualisations `Completed`) et, le cas échéant, le compteur « {n}/3 rendus ».

Cartes larges (trois colonnes égales, écart 8 pt, hauteur incluse dans le budget de rangée de 108 pt, fond `PANEL`, contour `SEPARATOR`, rayon 8) :

- En-tête de carte : étiquette de variante (A, B, C) en monospace + pastille moteur (« PixiJS » / « HyperFrames »; libellé complet `label()` en info-bulle).
- Intention de la variante (`proposal.label` comme titre court, `proposal.intention` en une à deux lignes tronquées).
- « Passages concernés » : identifiants dérivés des opérations (`UpsertPassage`, ancrages de passage), tronqués; tiret « — » si aucun.
- Statut de prévisualisation (petit, sous la carte) :
  - « Aperçu en attente » (`Pending`);
  - « Rendu de l'aperçu… » (`Rendering`, sans pourcentage faux — état indéterminé honnête);
  - « Aperçu prêt · 8 s » (`Completed`, durée réelle de la fenêtre);
  - « Échec de l'aperçu » + `error` tronquée (`Failed`);
  - « Moteur indisponible : {label} » (`EngineUnavailable`) — jamais de substitution silencieuse;
  - « Périmée — la composition a changé » si `base_revision != revision` (recouvre les autres statuts, contour `WARNING`).
- Sélection : le clic charge le fichier `preview.mp4` du rendu terminé dans le lecteur existant. Le fichier est présenté comme un seul clip temporaire du lecteur, placé sur la plage globale `[start_us, end_us)` de l'aperçu; la timeline visible et sa composition source ne sont ni clonées ni écrites. Si le curseur partagé est hors de cette plage, la sélection le place à `start_us`; sinon sa position exacte reste la même. Le MP4 garde son audio AAC. Le Desktop n'applique pas à nouveau les opérations pour simuler le rendu avec PixiJS : le fichier produit par le moteur déclaré est la source lue.
- Avant la lecture : vérifier le statut `Completed`, le `run_id`, projet, composition, révision, moteur, plage demandée, chemin du reçu, SHA-256, puis canonicaliser le MP4 et refuser tout chemin hors du dossier de preview attendu. Le serveur média local vérifie à nouveau l'empreinte du fichier. Un aperçu absent, un reçu incohérent ou une révision périmée désactive la sélection avec un message visible; aucun remplacement moteur et aucun rendu déclenché par le clic.
- « Comparer » : un clic charge le rendu terminé suivant parmi ceux qui partagent une même fenêtre globale; cliquer à nouveau alterne dans le même lecteur (sans minuterie ni lecture automatique). Le code charge le reçu correspondant à cette fenêtre afin que le curseur global reste fixe. Il faut au moins deux rendus terminés comparables; aucun second lecteur ni timeline clonée.

États de la rangée :

| État | Présentation |
| --- | --- |
| Aucun lot actif | Rangée absente; la partition remonte et la zone réservée est rendue au corps ou à la timeline. |
| Chargement du lot | En-tête de rangée et statut local; la hauteur réservée ne change pas pendant le chargement. |
| Lot en cours de rendu | Cartes visibles avec leurs statuts; « Comparer » inactif tant que moins de deux rendus sont prêts. |
| Lot appliqué | Le code courant retire le lot actif après application; ne pas dessiner une fausse carte « Appliquée » tant que le modèle ne conserve pas cet état. |
| Lot périmé | Contour `WARNING` sur les trois cartes + statut périmé; lecture et application désactivées, car la composition qui contextualisait le rendu n'est plus la révision active. |
| Fichier absent ou reçu illisible | Le statut du rendu reste visible, la lecture est désactivée avec une erreur locale; aucun fichier de remplacement ni fallback moteur. |
| Erreur de chargement du lot | Message d'erreur local dans la rangée (aucune boîte modale). |

## Variante compacte (largeur de travail < 920 pt)

- Les onglets **Script / Aperçu / Inspecteur** sélectionnent le panneau central visible; le contenu de chaque panneau défile dans sa propre zone. La partition reste sous le corps.
- Sous 840 points locaux, les onglets A/B/C sélectionnent une carte détaillée à la fois. « Comparer » reste dans l'en-tête et charge la variante suivante au clic. La rangée réserve 182 pt; le minimum compact de la partition est de 160 pt.
- La section « Système créatif » reste dans l'Inspecteur et ses commandes sont accessibles par défilement.

## Comportements à ne pas changer

- Aperçu partagé, curseur, raccourcis clavier, sauvegarde par révision, annuler/rétablir, barre d'actions, onglets **SCRIPT SOURCE / Bibliothèque**.
- Aucune écriture directe du lot par l'UI : la soumission et l'application passent par le CLI agent (`propose`, `apply-proposal`, `discard-proposal`); l'UI lit et présente. Toute action utilisateur supplémentaire (par ex. un bouton « Appliquer » ou « Écarter le lot » côté Desktop) est une proposition distincte, non incluse dans cette maquette.

## Motion proposée (contractuelle, egui 0.33)

- Sélection de carte : changement immédiat du contour (pas d'animation) — la lecture vidéo ne doit pas attendre.
- Alternance « Comparer » : permutation immédiate du contenu de l'aperçu; le curseur ne bouge pas.
- Groupes repliables : comportement `ui.collapsing` standard, sans animation supplémentaire.
- Aucune animation de la partition pendant la lecture.

## Décisions prises et limites de la validation

1. **Profil de coût UI** : les trois profils sont visibles; leur choix crée une révision et invalide les propositions fondées sur l'ancienne.
2. **Position** : la section Système créatif reste dans l'inspecteur et les cartes au-dessus de la partition; le panneau créatif de gauche de la référence utilisateur n'est pas repris.
3. **Prévisualisation des moteurs** : la sélection lit le MP4 terminé et son reçu dans le lecteur partagé. Le chemin est canonisé et confiné au dossier de preview attendu; aucune substitution de moteur ni rendu déclenché par le clic.
4. **Comparaison** : « Comparer » demande au moins deux rendus terminés sur une fenêtre commune et les alterne au clic dans le même lecteur. La capture synthétique contient seulement les états en attente, en cours et en échec : le bouton reste donc désactivé.
5. **HyperFrames** : le nom du moteur apparaît sur la carte, mais cette capture n'établit pas qu'un rendu HyperFrames soit disponible ou lisible.

## Résultats post-implémentation

- Le build `cargo build --locked --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit; son binaire porte le SHA-256 `55E319F34A90A43EF0E77C19F6758A257368E7E1E7A7E073385A7B2AB0BD86F7`.
- Les captures diagnostiques sont dans [le dossier post-build](postbuild-integrated-final-2026-11-02/README.md). En large, l'inspecteur montre les profils et le début des sections créatives, les trois cartes et la partition; le reste de l'inspecteur défile. En compact, l'onglet Inspecteur est sélectionné, avec les variantes et la partition visibles dessous.
- La fixture est synthétique et sans MP4 de proposition terminé. Elle montre les statuts en attente, en cours et en échec; elle ne valide pas un clic de lecture, l'audio du rendu, l'alternance réelle, les pixels CEF/WebView2, Release ou les gestes de souris.
- Les tests ciblés du stockage/preview ont réussi : 3 tests du filtre `proposal_preview` et 1 test `compare_uses_only_completed_previews_with_a_shared_window`. Ils ne remplacent pas la validation d'un `Completed` avec un MP4 réel.
