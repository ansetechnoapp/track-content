# Maquettes de Track Content Desktop

## Studio de montage · Visuels — 3 colonnes redimensionnables — 29 novembre 2026

[Écart code/capture, maquettes 1920 × 1028 et 1280 × 820, implémentation et captures post-build](studio-script-visuals-3columns-2026-11-29/README.md) : la vue **Visuels** passe de deux colonnes (galerie + lecteur empilé sur inspecteur) à trois colonnes redimensionnables **Galerie | Lecteur vidéo | Inspecteur**, avec bandeau d'import compact extrait de la grille, lecteur 16:9 pleine hauteur et fiche du candidat dédupliquée sous un en-tête repliable « Fiche détaillée & droits ». Repli en sélecteur `Galerie | Lecteur | Inspecteur` sous 868 px utiles. `cargo check --tests`, `panel_resize` (**8/8**), `script_visuals` (**103/103**), `git diff --check` et les deux captures `gui-diagnostics` (`1920 × 1028` et `1280 × 820`, `fixtureRevisionUnchanged: true`) confirment la parité visuelle ; les interactions souris/clavier continues en fenêtre live restent hors validation.

## Studio de montage · Châssis unique de timeline (Option A) — 28 novembre 2026

[Anatomie du châssis unique, maquettes pré-code, captures post-build 1920 × 1028 / 980 × 680 et spécification d'implémentation](studio-unified-timeline-chassis-2026-11-28/README.md) : implémentation Rust et validation visuelle unifiant les trois timelines divergentes (**Texte**, **Audio**, **Visuels**) sur la coque commune des six autres vues (`Montage vidéo`, `Timeline`, `Comparaison`, `Rythme`, `Code & Artefacts`, `Frame sélectionnée`) via le châssis partagé (`editing_studio_timeline_chassis.rs`, `UNIFIED_HEADER_WIDTH = 220/172 px`, règle `MM:SS.mmm`, barre d'outils 3 zones à repli compact, retrait de `Lire`/`PiP` dans **Visuels**). `cargo fmt --check`, `cargo check --tests` et `editing_studio` (`1038/1038`, 1 ignoré) passent ; les 6 captures `gui-diagnostics` post-build confirment le rendu large et compact. Les clics en fenêtre Desktop live et les 631 tests hors filtre restent hors de ce passage.

## Studio de montage · Visuels — Section Skills — 28 novembre 2026

[Maquette pré-code, captures diagnostiques post-build et audit visuel](studio-visuals-skills-2026-11-28/README.md) : ajout du troisième onglet **`Skills`** dans **VUES DU STUDIO → Visuels** exposant huit cartes de skills de recherche Internet/archives (routeur multi-sources, stock vidéo public, Wikimedia/Wikidata, Internet Archive, Musées & NASA, Icônes & SVG, YouTube & Clips, Recherche Web & presse), synchronisation avec le passage actif sur la timeline et modale de guide Markdown. `cargo fmt`, `cargo check --tests`, `skill` (`42/42`), `schema` (`30/30`) et `lot4_skills` (`1/1`) passent ; les captures post-build `1280 × 820` (`85DF13...` et `C6E439...`) confirment la parité visuelle sur profil diagnostique isolé.

## Studio de montage — Scène pilote Fable — 26 novembre 2026

[Pilote, captures natives diagnostiques et provenance vidéo/planche](fable-grid-components-2026-11-26/README.md) : timeline qui distingue trois composants graphiques de quatre textes éditables, skill lié, fiche source versionnée et planche ImageKit dédupliquée. La nouvelle maquette de provenance attend sa capture post-build. Le rendu vidéo reste à comparer en lecture continue avec la source.

[Refonte implémentée de l’inspecteur du playbook](fable-grid-components-2026-11-26/inspector-refonte-v1/README.md) : beat au playhead mis en avant, groupes secondaires repliables et capture diagnostique post-implémentation source-parité.

## Studio de montage — Inspecteur Texte — 25 novembre 2026

Implémentation de l’inspecteur texte décrit par les maquettes CapCut de référence : en-tête à onglets réellement réservé (36 pt), sous-onglets segmentés `Basique` / `Style & Cadre` et `Recettes` / `Images-clés`, grille libellé / valeur à colonne fixe, zone de saisie pleine largeur, `Taille` en curseur + champ `px`, alignement à trois icônes et grille de dix préréglages `Aa`. L’onglet `Animation` du clip texte est désormais branché et les recettes s’appliquent directement depuis la grille de cartes ; le lecteur natif rend aussi `TextTreatment` et les animations texte. `cargo fmt`, `cargo check --tests`, `text_audio` (34/34), `text_inspector` (3/3) et `native_playback::engine` (7/7) passent. **Non vérifié** : pas de capture diagnostique `Build-AgentUpdate.mjs` pour ce lot, donc la comparaison visuelle avant/après en fenêtre réelle reste à produire.

## Audio — suppression du bandeau supérieur et déplacement vers la timeline — 25 novembre 2026

[Baseline utilisateur, maquette pleine fenêtre, comparaison avant/après et spécification](audio-top-band-removal-2026-11-25/README.md) : suppression sous Windows du bandeau supérieur de la vue **Audio** (`Chronologie 01`, `Annuler`, `Rétablir`), déplacement du sélecteur `Chronologie 01` dans `draw_timeline_toolbar` à droite de `Annuler` / `Rétablir`, et rétablissement du calcul de la zone centrale de zoom/densité. Les tests ciblés `editing_studio_audio_ui` (32/32) et `windows_studio_views_omit_duplicate_top_title_and_free_top_space` (1/1) passent ; la capture diagnostique `Build-AgentUpdate.mjs --diagnostics` reste bloquée par des erreurs de compilation préexistantes dans `editing_studio_text_audio_ui.rs`.

## Contrôle de visibilité des vues sur la ligne « VUES DU STUDIO » — 25 novembre 2026

[Baseline utilisateur, trois états du bouton et menu ouvert, spécification](studio-views-visibility-sidebar-2026-11-25/README.md) : l’icône **Afficher ou masquer les vues du Studio**, jusqu’ici dans la barre de titre, est dupliquée à droite du titre **VUES DU STUDIO** de la sidebar (24 × 22, popup `BOTTOM_START`). Le contrôle de la barre de titre et le menu restent inchangés. `cargo fmt`, `cargo check` et les 844 tests ciblés `editing_studio` passent, et la preuve live a été obtenue dans un worktree isolé à `6004aab6` (les erreurs de compilation de `editing_studio_text_audio_ui.rs` viennent d’une autre session sur l’arbre principal) : ligne rendue à 1920 × 1028 / DPI 100 %, popup ancré `BOTTOM_START` à x 172–517 avec le contenu réel du projet, et décochage de **Visuels** depuis ce nouveau bouton qui retire bien la vue de la sidebar. Images et mesures dans `studio-views-visibility-sidebar-2026-11-25/live-proof-2026-11-25/`.

## Barre de menus native — regroupement sous « Menu » — 24 novembre 2026

[Baseline, exploration pré-code, captures post-build et audit correctif Browser](application-menu-dropdown-2026-11-24/README.md) : les menus **Fichier**, **Modifier**, **Affichage** et **Aide** sont regroupés dans **Menu** avec leurs commandes conservées; l’action panneau et Ctrl+J sont cohérents en Browser.

## Scripts agents — cockpit global — 24 novembre 2026

[Comparaison pré-code, dock historique, quatre maquettes et spécification](agent-scripts-cockpit-2026-11-24/README.md) : **Scripts agents** devient une destination globale à état séparé; catalogue, runs, console, scheduler et approbation convergent dans le nouveau cockpit. L’ancienne proposition de panneau partagé du 23 novembre est conservée comme historique, mais son parcours est remplacé.

## Sidebar Desktop — implémentation Option 1 — 24 novembre 2026

[Captures live et diagnostiques, propositions large/compacte, spécification, rapport d’audit et suivi post-build](sidebar-option1-2026-11-24/README.md) : en-tête sur une rangée de 28 px, bouton **Nouveau projet / montage** remonté sous l’en-tête/recherche, destinations globales en trois capsules d’icône, vues du Studio et liste de projets conservées.

## Thème global de toute l’interface — 23 novembre 2026

[Baseline, propositions synthétiques clair/sombre, spécification et captures post-build](global-theme-2026-11-23/README.md) : le réglage d’apparence s’applique uniformément à la barre de titre, la navigation, les écrans natifs, le dock et le Studio; **Automatique** suit le système.

## Timeline vide persistante — 23 novembre 2026

[Captures live post-build, enquête CapCut, maquettes et fiche d’implémentation](studio-empty-timeline-2026-11-23/README.md) : la règle et les rangées de timeline restent affichées dans **Frame sélectionnée** et **Audio** même sans composition active, sans créer ni sauvegarder de montage.

## Navigation globale dans la Sidebar — insertion initiale — 23 novembre 2026

[Capture utilisateur, diagnostic source courant, maquette déterministe et spécification](global-navigation-sidebar-2026-11-23/README.md) : première insertion de **Accueil agents**, **Nouvelle production** et **Paramètres** dans la Sidebar; retrait du bouton **Projets** redondant et du rail sur Windows. La présentation verticale et la position basse du CTA ont été remplacées par l’Option 1 du 24 novembre, référencée en tête de ce registre.

## Espace de production unifié — 23 novembre 2026

[Maquette large, variante compacte, inventaire fonctionnel et spécification de l’écran unifié](production-media-operations-unified-2026-11-23/README.md) : réunit Agents, Sites et médias, puis Journal et Inspecteur dans Accueil agents. L’implémentation retire les anciennes pages et leurs destinations; les liens d’exécution et de reprise ciblent le Journal intégré.

## Sidebar Projets unifiée — 23 novembre 2026

[Capture live pré-code, trois maquettes déterministes, spécification et garde-fou d’archivage](project-sidebar-unified-2026-11-23/README.md) : lignes de 28 points avec statut CapCut et kebab, menu contextuel, projets archivés repliables, création depuis la Sidebar et bascule du rail sans quitter le centre. L’archivage reste désactivé tant qu’aucun coordinateur canonique ne peut synchroniser `project/`, Studio/D1 et Desktop.

## Refonte complète de VUES DU STUDIO — 23 novembre 2026

[Huit maquettes déterministes, captures diagnostiques du build source courant, spécification et audit code/capture](studio-workspace-redesign-2026-11-23/README.md) : refonte proposée des destinations **Montage vidéo**, **Timeline**, **Texte**, **Audio**, **Visuels**, **Rythme**, **Frame sélectionnée** et **Lecteur vidéo**. La validation vise 1280 × 820; aucun Desktop live n’était disponible.

## Thème Studio Pro, Hub Projets, création, Copilote et sourcing — 23 novembre 2026

[Fiche de preuves framebuffer](studio-pro-hub-creation-sourcing-2026-11-23/README.md) : six captures
`gui-diagnostics` d’un même exécutable (Hub 1280 × 820 et 980 × 680, modale de création aux deux étapes,
section de sourcing avec ses trois états, Studio vide), leurs SHA-256, les couleurs mesurées pixel par pixel
et les commandes de reproduction. Quatre fixtures de diagnostic, activées par variable d’environnement,
sans réseau ni écriture dans le registre canonique. La fiche consigne aussi trois anomalies relevées à la
revue, dont deux à arbitrer : une bande vide d’environ 99 px au-dessus de la première carte active du Hub
(déjà présente hors des cinq modules livrés) et le rouge par carte pour une liaison simplement non vérifiée.

## Studio de montage — Vue Rythme — 22 novembre 2026

[Maquettes déterministes larges et compactes, comparaison aux captures diagnostiques synthétiques, spécification des trois générateurs et limites actuelles du séquenceur](studio-rhythm-2026-11-22/README.md) : nouveau panneau **Rythme** intégré à la Composition, sans modale teaser.

## Studio de montage — onglet Texte unifié — 22 novembre 2026

[Maquette déterministe](studio-texte-legendes-unifie-2026-11-22/proposal-unified-text-panel.png), captures post-build [large](studio-texte-legendes-unifie-2026-11-22/post-build/audit-large-2026-11-22/editing-studio-montage-video.png) et [compacte](studio-texte-legendes-unifie-2026-11-22/post-build/audit-compact-2026-11-22/editing-studio-montage-video.png), et [fiche d’audit](studio-texte-legendes-unifie-2026-11-22/README.md) : l’onglet latéral **CapCut** est remplacé par **Texte**. L’audit a corrigé les garde-fous d’ajout, le libellé de liaison et la synchronisation compacte; les deux captures confirment l’agencement du binaire compilé. Les actions restent à vérifier dans une fenêtre interactive.

## Légendes CapCut — panneau intégré et audit — 22 novembre 2026

Entrée historique pré-unification : l’onglet de premier niveau a depuis été remplacé par **Texte**; voir l’entrée actuelle ci-dessus.

Le panneau natif **CapCut** est intégré à Montage vidéo; le menu `+` de la timeline et l’onglet Texte & audio y mènent. La [référence UI/UX et le bilan des contrôles](../../native/track-content-desktop/docs/interface-ui-ux-reference.md) consignent l’architecture, les garde-fous, la capture live et les résultats complets. Capture du panneau dans le Desktop actif : `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\cb576803458fa8405352065797d60fe69d962c121ffe19aac1d90ccef87f7811.png` (SHA-256 `be19206d0d1a71f162f9985999c69946405e7e862441b0cb34cf43d4f193e678`). La migration n’a pas été lancée dans le projet utilisateur; la suite native reste bloquée par des erreurs actuelles du séquenceur d’images, détaillées dans la référence.

## Visuels et Texte & audio — espace de travail — 21 novembre 2026

[Implémentation, captures live de référence, propositions pré-code et suivi de validation](studio-visuals-text-audio-workspace-2026-11-21/README.md) : retirer les bandes d’édition superflues, automatiser sauvegarde/synchronisation de Visuels, corriger la grille et garder l’inspecteur de 380 px visible; replacer Annuler/Rétablir dans la toolbar de timeline de Texte & audio.

## Habillage B-Roll Express — 18 novembre 2026

[Baseline synthétique, proposition pré-code, capture post-build et état de validation](studio-broll-assembler-2026-11-18/README.md) : modale native de sources, stratégie voix/cadence/sélection, cadrage, aperçu de couverture et application annulable sur la Composition. La modale tient dans le viewport diagnostique 1280 × 820; les clics et l’insertion réelle restent hors de cette capture.

## Visuels du script — vignettes locales et lecture synchronisée — 17 novembre 2026

[Capture live, comparaison au code, maquette et contrat des cartes de média et du transport](script-visuals-media-playback-2026-11-17/README.md) : vignettes mises en cache, statut explicite, téléchargement local et playhead partagé de Composition dans Visuels.

## Timeline unifiée Composition — 15 novembre 2026

La règle du 14 novembre qui séparait le storyboard de la composition est remplacée. **Composition** porte maintenant les timecodes et les durées; Frames, Montage vidéo, Timeline, Audio et Visuels du script en affichent des projections synchronisées. Voir le [cahier des charges](file:///C:/Users/kevin/.gemini/antigravity/brain/d39871a0-6056-44fa-b743-b732966da0a3/cahier-des-charges-timeline-synchronisee.md), la [maquette proposée](studio-storyboard-timeline-2026-11-14/unified-timeline-proposed.png) et la [fiche historique du 14 novembre](studio-storyboard-timeline-2026-11-14/README.md).

## Studio Audio — restaurer le modal centré — 15 novembre 2026

[Captures utilisateur, contrat de portée/centrage et état de validation](studio-audio-tts-modal-center-2026-11-15/README.md) : rétablir le voile sombre limité au Studio et centrer **Générer une voix** dans son viewport adaptatif; les captures de référence ont un build non identifié.

## Voix off candidate directement sur la timeline — 14 novembre 2026

[Capture de référence, proposition, contrat et état de vérification](audio-timeline-candidate-2026-11-14/README.md) : Edge TTS et Gemini déposent un clip candidat avec waveform sur la piste Voix, sélectionné au point libre proche de la tête de lecture. Le clip garde sa provenance, se valide ou se rejette avec l’historique d’annulation, et expose les mêmes actions dans Audio et Montage vidéo.

## Studio Quiz — panneau gauche et inspecteur — 15 novembre 2026

[Captures baseline isolées, maquettes large/compacte et cas Desktop live](quiz-template-studio-2026-11-15/README.md) : catalogue Quiz dans le panneau gauche, inspecteur du clip dans l’Inspecteur existant; compositions 9:16 et 16:9 implémentées et testées dans l’interface. Le rendu et l’export vidéo restent à qualifier sans CEF 154/CLI HyperFrames.

## Studio Audio — réception et validation des rendus du projet — 12 novembre 2026

[Capture live, proposition de file d’écoute dans Sources et fenêtre de validation](studio-audio-project-result-review-2026-11-12/README.md) : les rendus vocaux locaux sont repris et écoutés dans le Studio, puis insérés à la demande après validation.

## Montage vidéo — créer une piste en déposant un clip — 12 novembre 2026

[Capture de référence, maquette, contrat et état de vérification](studio-timeline-drop-any-clip-2026-11-12/README.md) : déposer un élément de Médias sur la rangée après les pistes crée une piste et y insère le clip; y glisser un clip déjà placé le déplace vers une nouvelle piste. Une action **Annuler** restaure le montage. Le build diagnostique passe; le geste natif n’a pas été rejoué.

## Texte — Script global synchronisé avec la timeline — correction du 12 novembre 2026

[Capture de référence, proposition corrigée et limites de validation](studio-script-global-sync-2026-11-12/README.md) : Script rassemble les textes dispersés sur les pistes, reste modifiable, permet de rejoindre les clips source par clic, et se synchronise dans les deux sens sans déplacer ni retimer les éléments. La rangée synthétique **Passages** est retirée de la timeline Texte; les repères de revue restent séparés.

## Générateur de voix unifié dans le Studio Audio — 11 novembre 2026

[Comparaison au code, proposition Edge/Gemini et contrat d’implémentation](studio-audio-voice-generator-unified-2026-11-11/README.md) : un seul bouton **Générer une voix** ouvre une fenêtre commune où l’utilisateur choisit Edge TTS ou Google Gemini; chaque moteur garde son formulaire, sa génération, son aperçu et ses validations.

## Sources Audio — barre de commandes et rangement — 12 novembre 2026

[Référence live, proposition pré-code, implémentation et captures post-build](studio-audio-sources-layout-2026-11-12/README.md) : en mode large, le bouton, la recherche et le tri partagent une rangée; les filtres sont séparés des cartes. En compact, l’action garde sa rangée et la recherche s’étend.

## Comparaison détaillée du Studio avec CapCut — 11 novembre 2026

[Mesures, corrections intégrées et preuves diagnostiques](studio-capcut-parity-2026-11-11/README.md) : capture live CapCut 9.7, palette mesurée, aperçu noir, distinction des commandes d’agrandissement, playhead, timecode compact, hauteur et navigation de timeline, zoom **Maj + molette** et correction du chevauchement d’en-tête avec captures jusqu’au seuil responsive. Les gestes, CapCut Linkage et le rendu WebView2 restent à qualifier.

## Barre de lecture de Montage vidéo — timecode compact — 11 novembre 2026

[Capture diagnostique source, maquette pré-code et spécification](studio-preview-transport-2026-11-11/README.md) : réserver la largeur des quatre contrôles de lecture avant de dimensionner le curseur, afin que le timecode et le bouton Plein écran restent visibles à 980 × 780.

## Filtre discret des catégories Skills — 11 novembre 2026

[Capture utilisateur, état courant compilé, implémentation, captures après build, trois maquettes et spécification](montage-video-skill-category-filter-2026-11-11/README.md) : un filtre compact remplace les catégories multi-lignes de **Montage vidéo → Skills**; les catégories sur les cartes de ce catalogue sont grisées.

## Parcours commun du Studio — 11 novembre 2026

[Diagnostic et proposition fonctionnelle provisoire](studio-shared-workflow-2026-11-11/README.md) : points d'entrée script, audio et rushes; distinction des textes; ateliers sur une même composition; limites actuelles du bac à sable Visuels. Analyse documentaire, sans maquette approuvée ni modification UI. Capture live demandée mais échouée par timeout; captures utilisateur sans build identifié.

> Décision du 10 novembre 2026 : l’écran natif **Voix · Nettoyage et narration** est supprimé définitivement. Les maquettes Voix antérieures sont des archives et ne doivent pas être reprises. La génération TTS décrite dans l’atelier **Audio / Montage vidéo** est un parcours distinct.

## Menu d’actions des cartes Skills — 10 novembre 2026

[Capture utilisateur, comparaison au renderer commun, maquette ouverte et implémentation](skills-card-overflow-2026-11-10/README.md) : **Copier** reste direct; la fiche, les informations, la modification et la suppression passent dans une liste nommée derrière **⋮** sur chaque carte.

## Atelier Audio compact — aperçu initial et timeline toujours visible — 10–11 novembre 2026

[Capture live, comparaison Montage vidéo, maquette déterministe et contrat d’implémentation](studio-audio-compact-timeline-2026-11-10/README.md) : conserver les panneaux compacts Audio au-dessus d’une timeline à quatre pistes toujours visible; ouvrir **Aperçu** si aucun panneau n’a déjà été choisi.

## Correction du bord droit de la timeline Audio — 10 novembre 2026

[Captures utilisateur, maquette et contrat de correction](studio-audio-timeline-right-edge-2026-11-10/README.md) : le viewport Audio commence après les libellés fixes, occupe toute la largeur disponible et défile jusqu'à la fin du contenu.

## Studio Audio — cartes de sources et séparation des panneaux — 10 novembre 2026

[Capture utilisateur, proposition pré-code et implémentation](studio-audio-panel-spacing-2026-11-10/README.md) : cartes audio plus aérées et panneaux du mode bureau séparés par des marges visibles. Le code est modifié; l’identité du build de la capture n’a pas pu être confirmée et le build post-changement reste à faire.

## Multi-sélection Timeline, Lisibilité des actions de piste et Suppression de piste — 6 novembre 2026

[Captures utilisateur, recherche standards industrie, maquette fidèle et spécification](studio-timeline-multi-selection-2026-11-06/README.md) : multi-sélection dans la timeline (Ctrl + Clic, Shift + Clic, déplacement groupé synchronisé, suppression/scission groupée), inspecteur en lot homogène pour clips texte (protection du contenu textuel individuel, harmonisation par lot de taille, couleur, alignement, gras et position avec annulation unifiée), lisibilité du menu « Actions de la piste » avec jetons de contraste Studio, et suppression directe de la piste avec tous ses clips en cascade (annulable via Ctrl + Z).



## Captures vidéo du projet & Revue dans Frame sélectionnée — 6 novembre 2026



[Maquette 1920 × 1028, script de rendu, spécification et règles de cache](studio-video-frame-captures-2026-11-06/README.md) : nouveau mode dans **Frame sélectionnée** permettant d’échantillonner une vidéo du projet à chaque seconde avec algorithme intelligent anti-flou ou 1 s fixe, affichage en grille, bouton de purge du cache éphémère et annotation précise par Point, Zone, Corriger, Refaire, Remarque.



## Nettoyage visuel du Studio — 6 novembre 2026

[Capture utilisateur, comparaison aux diagnostics du build courant, propositions et contrat d’implémentation](studio-workspace-strip-cleanup-2026-11-06/README.md) : masquer la rangée globale d’onglets sur les écrans du Studio Windows et le bouton de partage de l’Inspecteur de Montage vidéo; garder les autres routes et le partage dans l’en-tête de composition.

## Correction : bibliothèque Effects dans Montage vidéo — 6 novembre 2026

[Recherche officielle, comparaison code/capture, maquette et contrat d’implémentation](studio-video-effects-2026-11-06/README.md) : **Effects** est une bibliothèque de filtres vidéo dans **Montage vidéo**, ciblée sur le clip sélectionné et réglée dans l’Inspecteur. Dans **Texte & audio**, garder **Skills** sans aperçu ni application de modèles par clic.

## Effects et partitions dynamiques — Texte & audio — 6 novembre 2026

[Décision antérieure, maintenant corrigée pour Effects](studio-effects-partitions-2026-11-06/README.md) : le rôle des **Skills**, des partitions, du bouton de copie et des chemins JSON reste applicable. La décision qui plaçait **Effects** dans **Texte & audio** est remplacée par la bibliothèque d’effets vidéo dans **Montage vidéo**, documentée [ici](studio-video-effects-2026-11-06/README.md).

## Option OpenToonz dans Montage vidéo — 5 novembre 2026

[Capture live, comparaison code/capture, maquette et contrat de navigation](studio-opentoonz-option-2026-11-05/README.md) : **OpenToonz…** dans **+ Importer** ouvre le précontrôle enregistré dans **Scripts agents**; le Studio reste ouvert. Le rendu PNG n’est pas converti ni ajouté automatiquement à la timeline.

## Format de sortie 16:9/9:16 et adaptation vidéo — 5 novembre 2026

[Capture live, comparaison code/capture, maquettes et audit d’implémentation](studio-video-format-toggle-2026-11-05/README.md) : choix **16:9 / 9:16** à la création et dans l’aperçu; cadrage **Ajuster / Remplir** par clip ou pour toutes les vidéos. Compilation et syntaxe vérifiées; fenêtre live et export final non relancés.

## Refonte du panneau Séquences — 5 novembre 2026

[Baseline live, captures utilisateur, proposition large/compacte, implémentation et captures post-build](studio-sequences-panel-redesign-2026-11-05/README.md) : la liste ordonnée gagne une hiérarchie pour les rangs, les sources, les horaires et les commandes de déplacement. Les gestes et règles existants sont conservés; les audits de code et de rendu large sont terminés. Le shell compact existant n’expose pas la liste Séquences.

## Audit du dézoom des timelines — 5 novembre 2026

[Capture live, comparaison du code Texte & audio, correction de la timeline Visuels du script et limites de validation](studio-timeline-zoom-out-2026-11-05/README.md).

## Refonte du panneau Script source — 5 novembre 2026

[Captures de référence, proposition large et compacte, contrat de comportement](studio-script-source-panel-redesign-2026-11-05/README.md) : l’éditeur laisse plus de place aux passages, affichés en cartes; les mots passent en grille avec horaires lisibles. Les actions de sélection, création et groupes sont conservées, les clips liés sont sélectionnés de façon cohérente et la précision interne reste intacte.

## Texte & audio — bibliothèque de mises en scène — 5 novembre 2026

[Maquette large, catalogue et contrat agent/UI](studio-text-audio-motion-library-2026-11-04/README.md) : premier catalogue exécutable de trois modèles typographiques, partagé par le Desktop et les agents via JSON + guide Markdown. L’aperçu temporaire se fait dans le lecteur partagé; l’application ajoute des clips texte et animations éditables. L’export HyperFrames et l’état compact restent à qualifier.

## Redimensionnement des panneaux de Montage vidéo — 4 novembre 2026

[Capture de référence et proposition des deux poignées](studio-vertical-panel-resize-2026-11-04/README.md) : les séparateurs entre Médias/Aperçu et Aperçu/Inspecteur deviennent glissables horizontalement en vue large. Les limites et l’état de validation figurent dans la fiche.

## Redimensionnement des panneaux des autres vues du Studio — 4 novembre 2026

[Inventaire, comportement, maquettes et captures post-build](studio-view-panel-resize-2026-11-04/README.md) : les séparateurs sont harmonisés dans Frame sélectionnée, Lecteur vidéo, Timeline et Texte & audio. Visuels du script conserve ses onglets exclusifs, sans séparateur de colonnes à déplacer.

## Glisser un plan depuis Séquences vers les pistes — 4 novembre 2026

[Capture utilisateur, proposition et capture diagnostique post-build](studio-sequence-clip-drag-2026-11-04/README.md) : le code déplace les plans narratifs vers une autre piste, les réordonne et translate tout le bloc au temps choisi, avec validation des verrous, collisions, groupes liés, clips libres, lecture seule et dépôts invalides. La build diagnostique est inspectée; le geste réel et le paquet release restent à qualifier.

## Bibliothèque — retrait de l’onglet Assets — 4 novembre 2026

[Comparaison de la capture et du code, puis maquette de la rangée](studio-library-assets-tab-removal-2026-11-04/README.md) : **Assets** répétait les médias et les actions déjà présents dans **Montage vidéo → Médias**. Le retrait ne touche ni les sources ni leur gestion; **Compositions** et **Rendus** restent accessibles. Le changement source n’a pas été compilé ni capturé après code.

## Lisibilité du Terminal intégré — 3 novembre 2026

[Référence live, variantes compacte et large, spécification](terminal-panel-clarity-2026-11-03/README.md) : les sessions restent sélectionnables en liste sous 560 points, avec leurs états et commandes lisibles; la console conserve son comportement et son espace.

## Visuels du script — V1 et suivi de recherche — 3–4 novembre 2026

[Historique de conception, V1 intégrée et suivi de recherche](studio-illustration-script-2026-11-03/README.md) : vue et timeline indépendantes, transfert explicite vers le montage, puis actions distinctes de recherche d’images et de vidéos dans Sites. Les captures post-build large/compacte et les limites sont dans le [compte rendu du 4 novembre](studio-illustration-script-2026-11-03/postbuild-research-2026-11-04.md); les propositions pré-code 23/24 restent identifiées comme références historiques.

## Médias manquants et récupération des sources — 3 novembre 2026

[Capture utilisateur, maquette déterministe et contrat de remplacement/retrait](missing-media-recovery-2026-11-03/README.md) : une carte identifie une source indisponible, propose de la remplacer depuis son fichier, ou de la retirer avec ses clips de façon annulable. Les vidéos de démonstration deviennent facultatives à la compilation et dans le paquet.

## Indication visuelle des pistes masquées — 3 novembre 2026

[Capture live, maquette, spécification et preuve post-build](studio-muted-track-indication-2026-11-03/README.md) : la capture logicielle confirme les clips gris sur une piste masquée et les couleurs conservées sur une piste visible; les clips restent sélectionnables et éditables.

## Système créatif Texte & audio — 2 novembre 2026

[Capture utilisateur, maquettes, intégration et preuves post-build](studio-text-audio-creative-system-2026-11-01/README.md) : la structure garde script / aperçu partagé / inspecteur / propositions au-dessus de la partition. Les profils et sept groupes créatifs sont intégrés; les captures post-build montrent les états synthétiques A/B/C en large et compact, avec leurs limites de validation.

## Sélecteur de composition à une seule option — 2 novembre 2026

[Maquettes du bandeau et contrat fonctionnel](studio-composition-selector-single-option-2026-11-02/README.md) : le nom reste visible sans flèche quand le projet contient au plus un montage; le ComboBox reste disponible à partir de deux compositions.

## Désactivation de la sélection de passages — 2 novembre 2026

[Capture live, maquette pré-code et contrat d’implémentation](timeline-share-selection-deactivation-2026-11-02/README.md) : le mode inactif retire les repères de partage posés sur les clips, conserve la composition et rend les gestes usuels; le nombre de cibles gardées apparaît sur **Partager cette sélection**.

## Assembler A/B dans Montage vidéo — 2 novembre 2026

[Proposition corrigée, capture native actuelle et deux états](studio-ab-montage-video-replacement-2026-11-02/README.md) : les occurrences A et B remplacent leur paire adjacente dans la séquence active, en blocs fixes de trois secondes, avec restauration en un seul **Annuler**. L'ancienne idée d'une nouvelle séquence reste archivée dans [l'exploration précédente](studio-ab-montage-video-concept-2026-11-02/README.md).

**Suivi — accès dans la barre de timeline :** [maquettes avant/après et contrat](studio-ab-toolbar-access-2026-11-02/README.md). Le bouton reste à côté de **Sélection de passages**; le panneau A/B est absent au repos et apparaît pendant l'opération.

## Exploration A/B dans Timeline — remplacée le 2 novembre 2026

[Ancienne proposition conservée pour l'historique](studio-ab-timeline-concept-2026-11-02/README.md) : cette destination a été remplacée par **Montage vidéo** après la précision de l'utilisateur.

## Bibliothèque à 50 % de la largeur du Studio — 1er novembre 2026

[Capture de référence, maquette déterministe et vérification post-build](library-half-width-2026-11-01/README.md) : le tiroir **Bibliothèque** prend la moitié de la largeur du Studio et suit les redimensionnements de la fenêtre.

## Navigation par onglets compacte — 31 octobre 2026

[Capture de départ, maquette de l’Option 1 et état de validation](workspace-tab-option1-compact-2026-10-31/README.md) : capsule active légère, onglets inactifs avec retour de survol, libellés sur une ligne et fermeture compacte.

## Bibliothèque dans Texte & audio — 31 octobre 2026

[Maquette et captures post-build](studio-library-tab-text-audio-2026-10-31/README.md) : l’accès **Bibliothèque** devient un onglet après **SCRIPT SOURCE**; la commande commune supérieure est ensuite retirée au profit des accès propres aux vues.

## Refonte visuelle et ergonomique de Montage vidéo — 30 octobre 2026

La [capture baseline, la maquette finale déterministe et la spécification](studio-montage-redesign-2026-10-30/README.md) proposent une refonte complète de la vue principale **Montage vidéo** : fin du double encadrement, en-têtes de 38 px dans la maquette (38 points egui dans le code), réorganisation des onglets Médias/Bibliothèque, aperçu portrait 9:16 avec cadre, Inspecteur structuré en groupes et timeline avec filmstrip. La capture post-build et la comparaison DPI restent à faire.

## Bascule du panneau Projets au survol — 30 octobre 2026

[Capture baseline, maquette annotée et contrat d’interaction](project-panel-hover-2026-10-30/README.md) : le survol ouvre le panneau temporairement, le clic maintient ou ferme son état, et la sortie des deux zones le replie après un bref délai de passage.

## Bouton plein écran de l’aperçu — 30 octobre 2026

La [capture de référence, la maquette et la fiche d’implémentation](studio-preview-fullscreen-relocation-2026-10-30/README.md) placent la commande **Plein écran** à gauche du menu **Panneaux du montage** dans la vue **Timeline**.

## Partage « Continuer les découpes » — 30 octobre 2026

La [capture utilisateur, les deux états de menu et le contrat du paquet autonome](studio-continue-cuts-2026-10-30/README.md) ajoutent un choix à l’icône de partage de l’aperçu : **Standard** ou **Continuer les découpes**. Le second prépare un contexte local que l’agent peut exécuter sur la suite contiguë des segments exemples.

## Onglet Bibliothèque dans Montage vidéo — 30 octobre 2026

La [capture annotée, la maquette déterministe et la fiche d’implémentation](studio-library-tab-2026-10-30/README.md) déplacent **Bibliothèque** de la barre supérieure vers l’onglet après **Médias**, tout en conservant l’accès compact et le panneau existant.

## Panneaux de Timeline dans l’aperçu — 30 octobre 2026

La [capture utilisateur, les deux états de maquette et la spécification](studio-panel-menu-2026-10-30/README.md) déplacent **Médias**, **Séquences** et **Inspecteur** du bandeau vers un menu d’icône en bas à droite de l’aperçu. Le menu s’ouvre au-dessus du bouton; le build compilé reste à capturer après libération du verrou Cargo actif.

## Panneau Médias près de l’aperçu — 29 octobre 2026

La [capture exacte, la spécification pré-code et les comparaisons source](studio-media-sidebar-2026-10-29/README.md) appliquent au bac gauche de Montage vidéo la présentation demandée : onglets soulignés, Importer à droite et carte média verticale. Le sélecteur de composition rejoint la barre supérieure pour garder la cible du panneau conforme à la référence.

## Montage vidéo — proposition experte V3 — 29 octobre 2026

La [V3, les explorations ImageGen, la relecture du code et la comparaison CapCut](studio-montage-expert-2026-10-29-v3/README.md) remplacent la V2 comme proposition : bandeau regroupé, panneaux latéraux plus compacts et priorité au lecteur et à la timeline. Le statut inline de rendu, les pistes vides et les onglets compacts sont requalifiés à partir du code courant; les changements de comportement restent explicitement proposés. Les maquettes ne constituent pas une implémentation.

## Studio de montage — nettoyage des pistes vides — 29 octobre 2026

La [capture de départ, les deux maquettes et la spécification](studio-empty-track-cleanup-2026-10-29/README.md) documentent le retrait automatique des pistes qui ne contiennent plus de clip et le dépôt d’un média dans la zone libre pour créer une piste.

## Sélecteur « Espace » dans le panneau Projets — 29 octobre 2026

La [spécification UX, l’implémentation et les captures natives](workspace-selector-project-panel-2026-10-29/README.md) placent le sélecteur global au-dessus de **PROJETS**. Sous Windows, il disparaît lorsque le panneau Projets est masqué; il ne revient pas dans la rangée supérieure.

## Fusion de l’en-tête du Studio avec la barre de vue — 29 octobre 2026

La [fiche d’implémentation, les maquettes et les captures post-build](studio-toolbar-merge-2026-10-29/README.md) documentent la fusion des actions de l’en-tête dans la barre de vue active, avec la navigation séparée.

## Montage vidéo — proposition de hiérarchie — 29 octobre 2026

Les [trois états proposés et la fiche de conception](studio-montage-hierarchy-2026-10-29/README.md) réunissent l’organisation des sources, l’aperçu, l’Inspecteur et la timeline; la recherche et les filtres Médias sont identifiés comme de nouvelles options à valider.

## Montage vidéo — comparaison CapCut et revue V2 — 29 octobre 2026

La [V2 corrigée, ses trois états, les comparaisons côte à côte, la relecture code/UI et les options futures](studio-montage-hierarchy-2026-10-29-v2/README.md) conserve les commandes actuelles, agrandit l’aperçu portrait et propose des colonnes équilibrées. Une capture native post-build vérifie les libellés et l’ordre, mais ses docks ouverts, sa fixture synthétique et son aperçu noir ne valident pas l’état pleine largeur avec média réel.

## Studio de montage — séparateur de timeline pleine largeur — 29 octobre 2026

La [maquette et la spécification](studio-timeline-full-width-2026-10-29/README.md) intègrent le séparateur pleine largeur à la bordure de la timeline avec une poignée plus discrète; le dock droit reste inchangé.

Le [suivi du 2 novembre](studio-timeline-full-width-divider-2026-10-29/gap-followup-2026-11-02/README.md) réduit l'espace vertical au-dessus de la timeline à l'espacement normal du layout; les captures large et compacte confirment l'absence de chevauchement.

## Sélection de passages à partager — 28 octobre 2026

La [maquette fondée sur la capture native, la spécification et la revue](studio-timeline-share-selection-2026-10-28/README.md) étend les actions de partage au contexte de plusieurs plages et clips, sans ajouter une conversation intégrée.

## Partager un instant ou une sélection — 28 octobre 2026

La [capture du build courant, les maquettes large/compacte et la spécification](agent-context-share-2026-10-28/README.md) placent **Partager cet instant** dans l’en-tête de l’aperçu et **Partager cette sélection** en haut de l’inspecteur, sans envoi automatique vers un agent.

## Projet actif dans le panneau Projets — 28 octobre 2026

La demande en cours place le titre du projet actif entre la recherche et la liste, à la pointe de la flèche jaune, et retire le titre du bandeau commun. Voir la [maquette et la comparaison code/capture](project-active-title-sidebar-2026-10-28/README.md).

### Proposition précédente — en-tête du Studio

La [fiche de conception antérieure](active-project-in-studio-header-2026-10-28/README.md) déplaçait le titre dans l’en-tête du Studio. Cette proposition est remplacée par la demande plus précise ci-dessus; l’en-tête du Studio garde son titre et son sous-titre de vue.

## Barre des onglets Windows — répartition de l’espace — 28 octobre 2026

La [fiche et la capture post-build](workspace-tab-reflow-2026-10-28/README.md) montrent les trois onglets ouverts entièrement visibles après suppression de la réserve inutile.

## Barre de titre — déplacement du bouton « + » — 28 octobre 2026

La [maquette pré-code et sa spécification](titlebar-plus-move-2026-10-28/README.md) placent le « + » à la position indiquée dans la barre de titre et conservent l’accès au menu local.

## Panneau global Projets — 28 octobre 2026

Le sélecteur de projet partagé quitte la barre commune pour un panneau gauche docké, avec icône globale d’affichage/masquage. La maquette initiale conservait le nom actif dans l’en-tête; la demande ultérieure le place entre la recherche et la liste dans le panneau. La [maquette initiale, la comparaison code/capture et ses limites](global-project-panel-2026-10-28/README.md) restent documentées.

La disposition confirmée le 28 octobre place **Projets à gauche, puis le rail de navigation à sa droite**. La baseline native, la maquette et l’implémentation sont consignées dans cette [fiche de conception](project-panel-order-2026-10-28/README.md); l’ancienne proposition de superposition y est conservée comme exploration historique.

## Studio de montage — grammaire visuelle CapCut — 28 octobre 2026

L’[inventaire code ↔ capture, les deux maquettes et la spécification de jetons](studio-capcut-visual-2026-10-28/README.md) préparent une vague purement visuelle sur les vues **Timeline** et **Texte & audio**. Les maquettes déterministes montrent les contrôles réels du produit avec la palette mesurée de la référence CapCut, sans ajouter ni renommer de commande. La police cible Inter n’est pas committée et attend une validation ; les maquettes emploient Segoe UI. Les captures natives de départ et les SHA-256 sont dans le dossier.

**Arbitrage des deux mesures du 28 octobre (décision utilisateur).** Deux références CapCut distinctes ont été mesurées le même jour : la capture **1919 × 1032** jointe à la demande (fenêtre complète, `studio-capcut-visual-2026-10-28`) et la capture **1919 × 542** du 26 octobre (`studio-capcut-timeline-2026-10-26/reference/capcut-timeline.png`, utilisé par `studio-capcut-visual-language-2026-10-28`). **C’est la table mesurée sur la 1919 × 1032 qui fait foi** ; elle se reproduit à l’identique sur les deux copies du même bitmap (0 pixel différent entre les empreintes `2cdf4d3d…` et `35cd937b…`). La table de la vague « langage visuel » n’est pas fausse, elle est relative à une autre image : ses px absolus et son gris `#6C6C6C` sortent du recadrage 542. Les deux dossiers sont conservés, aucun n’est supprimé.

## Studio de montage — langage visuel CapCut — 28 octobre 2026

La [fiche d'inventaire code/capture](studio-capcut-visual-language-2026-10-28/01-inventaire-code-capture.md) et le [brief des maquettes](studio-capcut-visual-language-2026-10-28/02-maquettes-brief.md) recentrent l'écran sur la grammaire visuelle de CapCut sans changer le comportement. Les [sept captures natives de référence](studio-capcut-visual-language-2026-10-28/baseline/) viennent du binaire du worktree, profil isolé, fenêtre maximisée ; la table de jetons est mesurée pixel par pixel sur la capture CapCut 1919 × 542.

Les [trois maquettes](studio-capcut-visual-language-2026-10-28/mockup/) sont déterministes : les deux vues sont un remap colorimétrique fonctionnel des captures réelles — mapping vérifié comme une fonction stricte de la seule couleur sur les 4 014 et 3 095 couleurs de la zone Studio, shell copié au bit près — donc aucun libellé ni contrôle n'a pu être ajouté ou perdu. La troisième est un spécimen typographique 2× opposant les polices réellement embarquées par egui 0.33 (Ubuntu-Light, Hack) à la grotesque neutre proposée.

Contraintes retenues et à ne pas répéter : egui 0.33.3 n'expose **ni interlettrage ni OpenType `tnum`**, et un seul fichier statique par famille, donc aucun gras sans ajout de police. Le gris secondaire `#A6A6A6` est **calculé**, non copié : `#6C6C6C`, mesuré dans la référence, tombe à 2,88:1 sur `#262626` et échoue sur du texte. Le passage de l'accent à `#00C1CD` est une exigence d'accessibilité mesurée (l'actuel `#109C80` tombe à 4,39:1 sur les fonds CapCut), pas un goût. Deux défauts sont visibles sur les maquettes et documentés : le contour du champ SCRIPT SOURCE s'efface à `#1E1E1E`, et trois contrastes étaient déjà rompus avant ce travail. **Aucun fichier de police n'a été ajouté ; la Gate 4 n'est pas ouverte.**

## Studio de montage — pastille compacte de relecture — 27 octobre 2026

La [capture de référence, la première carte rejetée, les maquettes et les captures natives de deux vues](studio-review-notification-2026-10-27/README.md) documentent la pastille compacte au premier plan, collée au coin inférieur droit du viewport Studio. Les maquettes sont clairement séparées des PNG capturés dans le binaire compilé.

## Sélecteur global de projet — numéros et recherche — 27 octobre 2026

La [fiche d’implémentation et les captures avant/après](project-selector-search-2026-10-27/README.md) documentent les identifiants numériques visibles et la recherche par numéro ou titre dans le menu global.

## Frame sélectionnée — planche intégrée et agrandie — 26 octobre 2026

La [spécification et la comparaison code/capture](studio-design-board-left-modal-2026-10-14/implementation-spec-2026-10-26.md) documentent la vue intégrée à côté de l’aperçu et le modal presque bord à bord sur toute la largeur du Studio. Les captures du [projet réel en vue intégrée](studio-design-board-left-modal-2026-10-14/capture-inline-real-project-1920x1032-post-build-2026-10-26.png), du [modal élargi](studio-design-board-left-modal-2026-10-14/capture-modal-real-project-1920x1032-post-build-2026-10-26.png), du [changement de frame](studio-design-board-left-modal-2026-10-14/capture-inline-selection-real-project-1920x1032-post-build-2026-10-26.png) et de la [vue compacte défilée](studio-design-board-left-modal-2026-10-14/capture-compact-scroll-real-project-1280x820-post-build-2026-10-26.png) vérifient le binaire courant avec la planche de Pompéi. Les captures synthétiques précédentes restent des références de géométrie.

## Studio — limites des voiles locaux — 26 octobre 2026

La [maquette annotée, l’analyse code/capture et les exceptions de portée](studio-overlay-scope-2026-10-26/README.md) établissent que les voiles liés au Studio restent dans son viewport, sous le shell global et avant le dock partagé. Un dialogue app-wide ne couvre ces commandes que pour une décision réellement bloquante.

## Studio de montage — organisation des panneaux — 26 octobre 2026

La [fiche de comparaison, les états proposés et le suivi d’implémentation](studio-layout-refinement-2026-10-26/README.md) reprennent la structure CapCut : médias ou séquences à gauche, aperçu au centre, inspecteur à droite et timeline en bas. La [proposition de suivi](studio-layout-refinement-2026-10-26/proposal-montage-add-menu.png) place le menu **+** dans la timeline de **Montage vidéo**, comme dans **Timeline**. La fiche distingue captures utilisateur, propositions pré-code, captures natives et surface WebView2.

Le suivi [hauteur de timeline réglable](studio-layout-refinement-2026-10-26/README.md#suivi--hauteur-de-timeline-réglable--26-octobre-2026) ajoute une poignée verticale bornée, avec déplacement à la souris et réglage clavier; la capture source reste identifiée comme un build inconnu.

## Timeline — panneaux latéraux repliables — 26 octobre 2026

Dans **Timeline** uniquement, les panneaux latéraux s’ouvrent depuis les commandes visibles **Médias**, **Séquences** et **Inspecteur**. La disposition repliée donne la largeur supérieure à l’aperçu; sous 920 points, un seul panneau peut remplacer l’aperçu à la fois, tandis que la timeline reste visible. La sélection d’onglet est propre à cette vue, afin de préserver le fonctionnement de **Montage vidéo**. Voir la [maquette, la comparaison et la fiche d’implémentation](studio-timeline-collapsible-panels-2026-10-26/README.md).

## Timeline du Studio inspirée de CapCut — 26 octobre 2026

La [fiche de conception et capture post-build](studio-capcut-timeline-2026-10-26/README.md) réunit le recadrage de référence, la première timeline et les captures de l’implémentation précédente. La [proposition corrigée](studio-capcut-timeline-2026-10-26/proposal-mixed-tracks.png) suit la décision utilisateur du 26 octobre : les pistes sont génériques et peuvent contenir des clips vidéo, image, texte et audio; aucune rangée n’est réservée à un type.

## Montage des rushs — 25 octobre 2026

La [fiche du Studio de montage](studio-rush-editing-2026-10-25/README.md) rassemble la capture live initiale, la maquette avant code et les contrats de coupe, suppression avec raccord et navigation temporelle. La maquette présente des rushs synthétiques; elle est distincte des preuves du binaire.

## Panneau repliable — Navigateur, Outils web et HyperFrames Studio — 24 octobre 2026

Le contrôle discret au bas du panneau permet de le réduire en rail de 40 points et de le réafficher depuis ce rail. Le même état est partagé par les trois surfaces. La [comparaison code/capture, les six états post-build et les limites CEF](browser-workspace-panel-toggle-2026-10-24/README.md) distinguent les propositions pré-code des captures diagnostiques.

## Menu principal « Espace » — choix actifs clarifiés — 24 octobre 2026

La [fiche et la spécification](primary-selector-trim-2026-10-24/README.md) documentent le menu principal à trois destinations et le suivi demandé pour afficher le choix actif dans le bouton **Espace** et le menu. Elles réunissent la capture diagnostique source, la maquette pré-code et les captures natives après changement, avec les limites du runner et du framebuffer CEF.

## Navigateur unifié — implémentation et bundle de diagnostic — 24 octobre 2026

Les trois vues **Navigateur**, **Outils web** et **HyperFrames Studio** sont maintenant intégrées sous l’écran Navigateur; Outils et HyperFrames utilisent des profils CEF dédiés. Le bundle de diagnostic a été construit et publié dans `latest.json`, sans activer le raccourci Windows ni qualifier la fenêtre. Le lecteur du Studio de montage conserve WebView2. La [fiche de comparaison, les visuels et les conditions techniques](browser-workspace-unification-2026-10-24/README.md) distinguent les maquettes des captures de l’application.

## Sélecteur des trois espaces au survol — implémenté et capturé — 24 octobre 2026

La [proposition, les captures avant/après et la spécification](browser-workspace-selector-hover-2026-10-24/README.md) remplacent la liste **ESPACES** toujours visible par un contrôle commun qui révèle les trois surfaces au survol et se ferme à la sortie de la zone. Les six captures après viennent du build source diagnostique et montrent le menu fermé/ouvert sur les trois vues; les captures utilisateur 1 et 2 montrent l’ancien shell, tandis que la capture 3 montre l’ancien bloc Navigateur dont le build reste inconnu. Le framebuffer egui n’inclut pas les pixels CEF.

## Simplification produit — tranche native et preuves live — 24 octobre 2026

Le dossier [maquettes, captures avant/après et décisions](product-simplification-2026-10-24/README.md) documente le retrait du raccourci Importer du rail, le panneau repliable **Données existantes** et le contexte projet unique dans le brief. Les maquettes pré-code distinguent les données synthétiques; les captures finales proviennent du bundle compilé.

## Motion Studio — refonte responsive implémentée et preuves live — 23 octobre 2026

La [comparaison avant/après des captures natives](motion-studio-refonte-2026-10-23/README.md) montre clairement le dock droit masqué puis affiché. Le bundle `704225ad…` remplace les longues rangées coupées par une bibliothèque verticale, un aperçu au ratio `9:16`, des réglages sous l’aperçu et une disposition compacte lorsque le dock réduit l’espace. La fenêtre après avec dock affiché montre un avertissement CEF dû au profil partagé déjà utilisé; la preuve porte sur la disposition native, pas le contenu WebView2.

## Motion Templates — repli compact implémenté; preuve courante partielle — 24 octobre 2026

La [preuve de code/capture et les propositions](motion-convergence-2026-10-24/templates-compact-reflow/README.md) traitent **Templates vidéo · 123**. Les trois captures à environ `420 pt` viennent du bundle historique `91d58ddf…`; la capture plus récente issue de `e5f35c4d…` montre le catalogue et le début des réglages à environ `790 pt`, sans le storyboard. Le dernier build `6f7501ca…` compile également le wrap des noms média longs, mais n’a pas été ouvert en fenêtre. Les seuils exacts, le clavier, le focus, les cas médias et les mesures de ressources restent à qualifier; ce lot ne permet pas de retirer Motion web.

## Comparaison vidéo A + B — implémentation et preuves live avant/après — 23 octobre 2026

Les [quatre captures natives avant/après](comparison-layout-redesign-2026-10-23/README.md) montrent le panneau droit masqué puis affiché. Le bundle compilé ouvre sur **Sources**, ajoute quatre étapes locales, et fait passer la navigation d’un rail vertical à une grille `2 × 2` selon la largeur centrale. Les fiches A/B se mettent côte à côte quand l’espace suffit et s’empilent quand le dock réduit la zone. Les anciennes maquettes SVG pré-code restent archivées dans le même dossier.

## Menus dans la barre de titre d’Outils web — 23 octobre 2026

La [capture de départ, la maquette pré-code, la spécification et la revue post-build](tools-titlebar-menu-restoration-2026-10-23/README.md) rétablissent **Fichier**, **Modifier**, **Affichage** et **Aide** dans la barre supérieure de `Screen::Tools`. La correction source sépare les menus des boutons de contexte/panneau, qui restent masqués sur Outils web pour éviter les doublons. La capture utilisateur n’identifie pas son build; la capture post-build egui confirme les libellés à `1280 × 820`, sans pixels WebView2. L’ouverture du menu reste à qualifier.

## Correctif — bouton Médias et barre Flow responsive — 23 octobre 2026

La [maquette, la grille responsive et les captures post-build](flow-project-media-button-2026-10-23/README.md) rendent le bouton **Médias** visible dans l’en-tête Flow et empilent le contexte et les actions quand le dock se resserre. La fiche documente aussi la conduite recommandée pour les longs menus sur téléphone.

## Proposition — Animation des captures CapCut avec et sans dock — 23 octobre 2026

La [planche panneau masqué](frame-animation-redesign-2026-10-23/comparison-panel-hidden.png) et la [planche panneau visible](frame-animation-redesign-2026-10-23/comparison-panel-visible.png) comparent les captures live du même écran à une maquette responsive distincte. La [spécification](frame-animation-redesign-2026-10-23/README.md) liste les changements exacts et distingue ce qui est prouvé par la capture de ce qui reste une proposition. Aucun changement Rust n’est appliqué.

## Correction — sélecteur global dans Navigateur — 23 octobre 2026

Les [captures live, la maquette composée et la spécification](global-project-selector-2026-10-23/README.md) rétablissent le sélecteur existant au-dessus du Navigateur plein écran. Le correctif source conserve le contrôle commun de changement de projet et rend les popups accessibles au-dessus des moteurs intégrés. Nouveau binaire et revue visuelle post-compilation différés sur décision utilisateur pendant le build CEF.

## Proposition — recomposition de Projets avec les deux états du dock — 22 octobre 2026

La [planche avant/après, la maquette panneau masqué/affiché et la spécification](projects-panel-redesign-2026-10-22/README.md) réorganisent les projets actifs en grille responsive, regroupent l’état du registre et rapprochent **Créer un projet** du titre. L’avant avec dock affiché provient d’une capture v5.19 archivée du 8 octobre; l’avant masqué est une reconstitution signalée. Aucune capture du build courant ni modification Rust n’est revendiquée.

## V2 implémentée — Sites et médias — 23 octobre 2026

La [planche avant/après à quatre vues et la spécification](sites-media-composition-refonte-2026-10-22/README.md) montrent le panneau droit affiché/masqué. Le code natif adopte la V2 : dock Sites de `390 px` par défaut, recherche en bandeau dès `700 px`, Favoris plafonnés à `360 px` et Tâches dans l’espace restant; sous `700 px`, les cartes s’empilent. La largeur des autres écrans demeure indépendante. La compilation et les captures post-build attendent la fin du build CEF qui détient le verrou partagé.

## 21 octobre 2026

- [Sélecteur de projet et bouton « + » après Espace](global-project-selector-toolbar-2026-10-21/README.md) : maquette, spécification, captures utilisateur et revue diagnostique post-build.
- [Voix · refonte de l’écran](voice-narration-refonte-2026-10-21/README.md) : trois maquettes déterministes pour la décision chargée, l’erreur de session et le défilement bas; l’exploration ImageGen est conservée séparément. Le Desktop était arrêté et le build des captures utilisateur n’est pas identifié; ces propositions ne sont pas une validation native.

## Deux profils pour une voix enregistrée — 20 octobre 2026

La [maquette et la spécification](voice-profiles-2026-10-20/README.md) présentent la création guidée des deux profils de timbre déjà validés, **plus grave** et **plus claire**, avec écoute intégrée, source préservée et réglages gérés par le script local.

## Liste consultable de sites favoris — 20 octobre 2026

À la demande de l’utilisateur, l’écran **Sites et médias** présente une carte **Sites favoris** sous la recherche. Elle suit les URL HTTP/HTTPS du dossier CEF **Autres favoris → site content**; **Ouvrir** et **Gérer les favoris** basculent vers Navigateur, et **Ajouter une URL** délègue la création à Chromium. Renommage, déplacement et suppression restent dans le gestionnaire Chromium. Voir la [maquette, la comparaison avec la capture utilisateur, la spécification et la revue post-build](sites-favorites-management-2026-10-20/README.md).

## En-tête responsive du Studio de montage — 20 octobre 2026

La [correction ciblée de l’en-tête](studio-header-responsive-2026-10-20/README.md) sépare les contrôles à 1 180 points et empile le sélecteur et les commandes sur les fenêtres étroites. Les maquettes et la spécification gardent les libellés et actions actuels.

## En-tête du panneau partagé — implémentation auditée — 19 octobre 2026

L’[implémentation de la maquette corrigée et sa revue post-build](work-panel-header-removal-2026-10-19/README.md) retirent la rangée locale du dock et sa croix de masquage, puis placent **Agrandir/restaurer [ ]** dans la barre du Terminal, près de **Démarrer/Arrêter**. Le « + » global reste dans la barre principale. `cargo check`, le build de diagnostic, rustfmt et le diff check passent. La capture native confirme la disposition dans l’état synthétique **Studio de montage / Terminal**; le dock large et un projet réel restent à vérifier.

## Accès permanent à Terminal et Ports — 19 octobre 2026

Le premier lot de la [maquette et sa capture post-build](persistent-terminal-ports-plus-2026-10-19/README.md) ajoutait au « + » de la barre supérieure **Terminal**, **Ports locaux** et **Nouveau terminal PowerShell**. Le bundle initial montrait ce contrôle dans l’état Navigateur où le rail partagé n’apparaît pas; la vue Terminal faisait réapparaître le rail. Le recouvrement CEF reste une hypothèse, pas un mécanisme confirmé.

**Reprise implémentée le 19 octobre (inventaire historique) :** le menu global reprenait toute la liste du « + » du panneau : **Agents**, **Navigateur intégré**, **Terminal**, **Journal**, **Ports**, **Sortie**, **Nouveau terminal** et **Ouvrir une image ou une vidéo…**. Depuis le retrait du chat le 28 octobre, **Agents** n’est plus une entrée; une ancienne préférence qui le cible ouvre **Accueil**. Le [dossier et la capture native post-build](persistent-terminal-ports-plus-2026-10-19/README.md) et la [spécification](persistent-terminal-ports-plus-2026-10-19/full-menu-spec.md) consignent l’état vérifié à l’époque.

## Décision actuelle — Barre de titre sombre et compacte — 19 octobre 2026

La nouvelle [maquette et spécification](titlebar-menu-dark-2026-10-19/README.md) applique la référence sombre montrée par l’utilisateur. Elle garde la marque, les quatre menus français et les commandes de fenêtre existantes, sans reprendre les icônes de navigation de l’exemple. La direction claire du 18 octobre est conservée ci-dessous comme étape antérieure; la rangée de travail reste inchangée.

## Commandes globales dans la barre de titre — implémentation auditée — 19 octobre 2026

La [maquette, la revue de l’implémentation et sa capture post-build](titlebar-work-controls-2026-10-19/README.md) placent **Navigateur**, **Contexte actif**, **À droite** et **En bas** dans la barre de titre, juste avant les contrôles Windows. La capture diagnostique native confirme les quatre icônes dans le titre et le « + » conservé dans la barre des onglets. L’audit a aussi corrigé une première interprétation erronée qui déplaçait le « + »; le second visuel utilisateur confirme que seules les quatre icônes fléchées sont visées.

## Correction ciblée — Menus visibles dans Navigateur — 19 octobre 2026

La [maquette et les critères de revue](browser-titlebar-menu-restoration-2026-10-19/README.md) rétablissent `Fichier`, `Modifier`, `Affichage` et `Aide` dans `Screen::Browser`, conformément à la demande utilisateur du 19 octobre. À cette date, **Outils web** conservait sa variante sans menus; la demande du 23 octobre les étend maintenant à `Screen::Tools` (voir la proposition ci-dessus). La barre de 38 points et les commandes existantes restent inchangées.

## Proposition précédente — Barre de titre avec menus et sans titre visible — 18 octobre 2026

À la suite de la demande de déplacer **Fichier**, **Modifier**, **Affichage** et **Aide** dans la barre de titre, puis de supprimer le texte visible **Track Content Desktop**, la [maquette et la spécification](titlebar-menu-2026-10-18/README.md) montrent l’icône suivie des quatre menus. Les commandes de fenêtre restent à droite; les onglets et commandes de travail restent sur la rangée suivante. La source est compilée; une capture d’une fenêtre du build correspondant reste à faire.

## Décision actuelle — Sessions et onglets en overlay dans le Navigateur docké — 15 octobre 2026

La [maquette ciblée, la spécification et les captures post-build](right-dock-navigator-overlay-2026-10-15/README.md) gardent le Navigateur sur toute la largeur du dock et ouvrent **Sessions et onglets** en overlay. Cette décision remplace la proposition de rail permanent archivée dans [la refonte précédente](right-dock-navigator-redesign-2026-10-15/README.md); le rail latéral de l’écran Navigateur plein écran reste inchangé.

## Proposition précédente — rail permanent du Navigateur docké — 15 octobre 2026

Cette maquette a précédé la décision overlay et ne décrit plus le dock actuel. Ses observations et captures restent conservées pour l’historique; elles ne justifient pas le retour au rail permanent.

## Style du panneau Sessions du Navigateur — 14 octobre 2026

La [maquette, la spécification des contrôles et la comparaison code–capture](browser-session-panel-style-2026-10-14/README.md) resserrent le menu de session, rendent **Renommer** lisible et font remonter **ONGLETS** dans le rail. Le style est implémenté et compilé (SHA-256 `3f3660c0eff079431fc3fd980df94c3ecf2d1e87c10320ae70e1e3c751b2f613`); l’état ouvert reste à confirmer dans une capture native post-build.

## Sessions isolées et vue « Principal » — 19 octobre 2026

La [maquette et sa spécification](browser-principal-session-overview-2026-10-19/README.md) conservent la liste filtrée par session et ajoutent une vue virtuelle qui regroupe tous les onglets sous leur dossier de session. Les groupes de cette vue s’ouvrent par défaut.

## Sessions du navigateur — conserver la page visible — 14 octobre 2026

La [maquette et la spécification](browser-session-menu-visible-2026-10-14/README.md) gardent Chromium visible lorsque le menu de session tient dans le rail large. Le mode compact masque encore temporairement l’enfant CEF quand son menu le recouvre.

## Outils web — panneau partagé masqué — 14 octobre 2026

La [capture comparée, la maquette pré-code et les critères d’implémentation](tools-web-panel-hidden-2026-10-14/README.md) retirent le dock partagé, ses icônes d’ancrage **À droite / En bas** et le bouton **Terminal** de `Screen::Tools`. **Contexte actif** reste visible; la préférence globale du dock est conservée pour les autres écrans.

## Navigateur — afficher directement la page active — 14 octobre 2026

La [maquette, le diagnostic de restauration CEF et la spécification](browser-direct-page-2026-10-14/README.md) gardent le rail vertical, rendent le viewport à la page active et retirent le champ egui de secours, **Aller** et le statut informatif des favoris. L’identité du build de la capture utilisateur est inconnue; la vérification post-correctif est documentée séparément.

## Navigateur — marge du rail et relance conditionnelle — 14 octobre 2026

La [maquette, les seuils responsive et les états de favoris](browser-left-rail-spacing-2026-10-14/README.md) ajoutent des insets adaptatifs au Navigateur plein écran et réservent **Réessayer** aux erreurs de synchronisation réellement récupérables.

## Navigateur — supprimer la bande supérieure — 14 octobre 2026

La [capture du build, la maquette et la vérification post-build](navigateur-entete-compacte-2026-10-14/README.md) retirent la bande vide de `Screen::Browser` et déplacent son icône à droite de **Favoris**, avec une marge et un espacement réservés.

## Retours de problème du Navigateur — 14 octobre 2026

La [comparaison de la capture, les états et la spécification](navigator-error-feedback-2026-10-14/README.md) déplacent les erreurs et avertissements du Navigateur intégré dans un bandeau bas fermable. Le suivi demandé compacte FLOW et le projet cible sur une ligne, retire l’aide générique et déplace aussi le blocage des données métier vers ce bandeau.

## Sélecteur d’espace principal à droite — 14 octobre 2026

La [comparaison capture–maquette et la spécification](primary-section-selector-right-2026-10-14/README.md) déplacent le sélecteur actif vers le bord droit de la barre supérieure; le groupe d’icônes existant se décale à gauche.

## Outils web — sélecteur principal à droite — 14 octobre 2026

La [capture comparée, la maquette pré-code et la spécification](tools-primary-section-selector-2026-10-14/README.md) remplacent les trois boutons de destination par le sélecteur commun, actif sur **Outils web** et aligné au bord droit.

## Navigateur intégré — Atelier avec onglets verticaux adaptatifs — 14 octobre 2026

La [maquette pré-code](browser-panel-atelier-vertical-responsive-2026-10-14/README.md) conserve la direction Atelier retenue comme base de travail et compare le rail compact, resserré et large. Les captures Zen Browser de l’utilisateur servent de référence au redimensionnement; le prototype seul est prêt pour revue, aucune source Rust n’a changé.

## Contexte actif du navigateur Flow — 14 octobre 2026

La [maquette et le diagnostic code–capture](flow-project-context-2026-10-14/README.md) distinguent l’identité active du projet de ses données métier importées dans Desktop. Flow affiche le projet canonique et garde ses commandes d’import désactivées tant que ces données manquent.

La [maquette ciblée du bandeau](flow-project-header-inline-2026-10-14/README.md) déplace le contexte du projet dans la rangée **Navigateur intégré** sur les fenêtres larges. Le suivi [des actions média](flow-media-actions-header-2026-10-14/README.md) déplace aussi les deux boutons à gauche de **Favoris** et **Ouvrir**; la carte compacte reste le repli.

## Alignement du lecteur vidéo — 14 octobre 2026

La [maquette avant code et la spécification](studio-reader-width-2026-10-14/README.md) donnent à la barre de commandes la même largeur et le même axe que le cadre 16:9, aux tailles large et compacte.

Les captures post-build [980 × 680](studio-reader-width-2026-10-14/post-build/verified6-compact-980x680/editing-studio-video.png) et [1600 × 1000](studio-reader-width-2026-10-14/post-build/verified5-wide-1600x1000/editing-studio-video.png) confirment l’alignement et la visibilité du groupe Volume sur les deux formats.

## Conversation et pilotage des agents — 12–13 octobre 2026

**Historique :** cette maquette documente le panneau de conversation Agents, retiré le 28 octobre 2026. Le backend technique d’événements et les commandes de correction restent disponibles. Le partage local actuel est décrit dans la [maquette instant/sélection](agent-context-share-2026-10-28/README.md). La [maquette historique du panneau](agent-link-2026-10-12/README.md) précède son implémentation; le canal restant est décrit dans le [guide live](../../native/track-content-desktop/docs/agent-first/live-control.md).

## Sites et médias — navigateur dans le panneau droit — 12 octobre 2026

La [maquette pré-code, la spécification et les captures post-build](sites-browser-to-dock-2026-10-12/README.md) réservent l’écran central à la recherche et aux tâches média; les favoris, l’adresse, le navigateur Sites et la sélection Flow sont dans l’unique onglet Navigateur du panneau droit.

## Navigateur sur toute la surface — 14 octobre 2026

L’[écran Navigateur étendu, sa spécification et les captures pré/post-build](navigateur-ecran-etendu-2026-10-14/README.md) ouvrent le navigateur partagé depuis le sélecteur ou l’icône près de Contexte actif et lui donnent toute la surface de travail native.

À la demande de l’utilisateur, la [correction d’en-tête](navigateur-ecran-etendu-2026-10-14/minimal-shell-implementation-spec.md) retire de cet écran les menus, les onglets d’espace, l’icône **Contexte actif** et les icônes d’ancrage encadrés dans sa capture; le sélecteur et **Navigateur** restent visibles. L’audit post-build a corrigé l’omission initiale de l’icône **Contexte actif**.

La [capture post-audit Navigateur](navigateur-ecran-etendu-2026-10-14/post-audit-browser-minimal-shell-1280x820.png) confirme le masquage de tous les contrôles encadrés, y compris **Contexte actif**; la [capture Accueil](navigateur-ecran-etendu-2026-10-14/post-audit-shell-restored-home-1280x820.png) confirme leur retour hors du Navigateur.

À la demande du 14 octobre, le [bouton permanent Ouvrir](navigateur-ecran-etendu-2026-10-14/open-button-removal-spec.md) est retiré de l’en-tête partagé; l’action **Réessayer** apparaît dans le bandeau d’erreur après un échec de démarrage CEF. La [maquette issue du framebuffer](navigateur-ecran-etendu-2026-10-14/navigateur-sans-bouton-ouvrir.png) et les [captures pré/post-build](navigateur-ecran-etendu-2026-10-14/README.md#retrait-du-bouton-ouvrir--14-octobre-2026) documentent ce delta ciblé.

La demande suivante retire le sélecteur uniquement de `Screen::Browser` et transforme son icône en bascule vers l’onglet précédemment actif. Cette décision remplace le maintien du sélecteur sur cet écran. Voir la [maquette et la spécification de retour](navigateur-ecran-etendu-2026-10-14/toggle-retour-2026-10-14/README.md).

## Onglets verticaux du Navigateur — 13 octobre 2026

La [maquette pré-code, la comparaison avec l’interface existante et les captures post-build](browser-vertical-tabs-2026-10-13/README.md) ajoutent des pages CEF indépendantes au dock Navigateur, avec sélection, fermeture, popups dans un onglet et restauration locale des adresses.

## Favoris natifs Chromium — 13 octobre 2026

La [maquette corrigée, la revue code/capture et les captures runtime](sites-native-bookmarks-2026-10-13/README.md) confient la gestion à `chrome://bookmarks/`, transfèrent une fois l’ancienne liste et gardent un cache persistant pour le diagnostic.

## Barre native des favoris Chromium — audit — 13 octobre 2026

Après clarification, la rangée egui proposée par erreur est retirée. L’[audit du runtime, la référence vidéo et les captures du build](sites-bookmarks-accessibility-2026-10-13/audit-native-toolbar.md) montrent que l’hôte CEF actuel ne rend pas la barre native; son intégration dans le dock exige une évolution de l’hébergement.

## Navigateur intégré — propositions visuelles — 14 octobre 2026

La [V2](browser-panel-redesign-v2-2026-10-14/README.md) présentait deux compositions du dock partagé : **Atelier de repérage** et **Navigation immersive**. L’utilisateur a retenu Atelier comme base pour la proposition verticale en revue. La barre Chromium visible est une intention conceptuelle portée par le chrome CEF, pas une capture du build courant. La première exploration [graphite et sauge](browser-panel-redesign-2026-10-14/README.md) reste archivée après le retour utilisateur. Aucune de ces propositions n’est implémentée.

## Entrée Sites et médias dans le rail — 12 octobre 2026

La [maquette pré-code, la spécification et la revue](sites-rail-entry-2026-10-12/README.md) placent **Sites et médias** dans le rail gauche, sous Paramètres, et gardent l’écran hors du sélecteur des espaces principaux.

## Retrait du raccourci Outils web du rail — 13 octobre 2026

La [maquette, la spécification et la revue](remove-tools-rail-shortcut-2026-10-13/README.md) retirent le doublon **Outils web** du rail; l’accès reste dans le sélecteur supérieur et les onglets.

## Sélecteur d’espace principal — 12 octobre 2026

Le [sélecteur implémenté, sa spécification et ses captures avant/après](primary-surface-selector-2026-10-12/README.md) regroupent `Atelier natif`, `Outils web`, `Studio de montage` et `HyperFrames Studio`; le contrôle fermé ne montre que l’espace actif.

## Retrait du raccourci Bibliothèque supérieur — 11 octobre 2026

La [maquette pré-code, la spécification et la capture diagnostique post-build](library-shortcut-removal-2026-10-11/README.md) retirent l’icône Navigation de la barre supérieure de l’Atelier natif. L’accès Bibliothèque du rail gauche et la commande du menu `Affichage` restent disponibles. Le snapshot post-build confirme le bandeau avec un accueil synthétique projectless en thème clair; l’identité du build de la capture utilisateur n’est pas connue.

## Commande d’agrandissement du panneau droit — 11 octobre 2026

La [capture live, la maquette pré-code et la spécification](right-panel-expand-control-2026-10-11/README.md) déplacent l’icône d’agrandissement après les onglets du panneau droit vers son bord supérieur droit. Le test egui couvre quatre largeurs et les états agrandi/restauré; la capture du profil isolé n’ouvre pas le panneau droit, donc le nouvel alignement reste à observer visuellement dans cet état.

## Contexte actif hors du dock — 11 octobre 2026

La [maquette, la fiche flottante et la notification](context-active-popover-2026-10-11/README.md) retirent « Infos projet » du panneau droit. L’icône Contexte ouvre les détails au survol ou au clic; les changements de contexte affichent une notification cliquable qui disparaît après trois secondes. L’audit de suivi a supprimé une dernière réservation de largeur héritée et ajouté des tests de migration; les captures finales incluent la troncature d’un titre long.

Correction ciblée du 10 octobre: [titre d’accueil adaptatif](resize-fix-2026-10-10/README.md), maquette créée et revue avant le correctif du chevauchement avec le bouton. Le [rapport de validation](../../memory/2026-10-10/desktop-cef-white-render.md) lie les captures natives avant/après.

## Navigateur unique — 9 octobre 2026

La [maquette du navigateur intégré](sites-browser-2026-10-09/README.md) répond aux captures rejetant le cadre Chrome, la marge grise et les problèmes de frappe/collage. Elle conserve les commandes natives; le document du site occupe tout le panneau. La comparaison code/captures et la revue de l’image sont consignées. La nouvelle vue CEF reste à observer en fenêtre; cette maquette ne prouve pas une connexion Google.

## Dock Navigateur — commandes médias près de « Aller » — 10 octobre 2026

La [maquette, l’audit et la preuve native après implémentation](sites-browser-controls-2026-10-10/README.md) retirent « Connexion Google » du dock Navigateur et déplacent « Sélectionner les médias » et « Importer (N) » sur la ligne d’adresse, à côté de « Aller ». Le test natif confirme le rendu du dock et 240 mouvements continus de redimensionnement sans viewport blanc.

## Sélection, import vérifié et médias du projet — 10 octobre 2026

La [maquette ciblée, ses états et ses deux sources WEBP réelles](project-media-import-2026-10-10/README.md) précèdent les changements de cette tranche. Elle complète le placement existant près de « Aller », retire le bouton Google redondant, rend le résultat d’import vérifiable et ajoute une galerie rattachée au projet exact. Les maquettes sont une spécification visuelle, pas une preuve UI; les captures du build et les contrôles d’import seront ajoutés après réalisation.

## Refonte complète — 8 octobre 2026

La demande couvrait toutes les interfaces natives de Track Content Desktop. Le shell natif « Outils web », sa WebView2 et ses docks restent inclus; les pages métier React `/tools` étaient explicitement laissées de côté dans cette refonte. La galerie de base v5 comprenait 37 vues. Les sections datées ci-dessous consignent l’historique de cette exploration. Les maquettes **Compilation rapide** d’octobre sont conservées comme archives; l’écran a été retiré le 18 novembre 2026 et ne doit pas servir de référence actuelle. La maquette distincte **Habillage B-Roll Express** et son statut se trouvent en tête de ce registre.

La v5.21 est maintenant implémentée dans l’écran natif Nouvelle production : catalogue, brief gardé, plan réel et revue humaine séparée. Les captures après implémentation couvrent les états de catalogue et de brief, avec et sans projet synthétique, à 1600 × 1000 et à 980 × 680. Le rendu d’un plan persistant et de sa revue reste à vérifier. Voir les [captures et leurs limites](refonte-2026-10-08/v5.21-production-flow/README.md).

**Statut après comparaison utilisateur — v1 à v4 ne sont pas des références d’implémentation.** V1 inventait ou omettait des états. V2 corrigeait les données tout en gardant la même géométrie. V3 et v4 ont ensuite conservé les bandes, la répartition en colonnes et les docks de l’existant; l’utilisateur a signalé que cela ne constituait pas une refonte de zéro. La v5 sert de référence de shell; les reprises page par page sont comparées au code et aux captures avant implémentation. La refonte globale reste en cours. Le [rapport de comparaison](refonte-2026-10-08/COMPARISON-AUDIT.md) contient les captures comparées et les écarts.

### Proposition v5 — Focused Workspace

La v5 retire la colonne de catalogue persistante, fusionne les menus et les onglets dans un bandeau de commandes, garde les destinations sur le rail, et déploie le catalogue sur demande. L’accueil conserve projet, identifiants, exécutions, erreurs, actions, menu du Terminal et autres états observés.

- [Accueil v5 avec Terminal et menu](refonte-2026-10-08/v5-focus-workspace/native/home-active-terminal-menu.png)
- [Bibliothèque déployée depuis le rail](refonte-2026-10-08/v5-focus-workspace/native/module-library-open.png)
- [Galerie des 18 modules natifs v5](refonte-2026-10-08/v5-focus-workspace/native/modules-v5-contact-sheet.png)
- [Galerie des panneaux v5](refonte-2026-10-08/v5-focus-workspace/native/docks-v5-contact-sheet.png)
- [Spécification v5 et correspondance par écran](refonte-2026-10-08/v5-focus-workspace/implementation-spec.md)
- [Reprise v5.1 — Voix et preuves de contexte actif](refonte-2026-10-08/v5.1-audited-workspaces/README.md)
- [Reprise v5.2 — Nouvelle production avec le profil réellement sélectionné](refonte-2026-10-08/v5.2-audited-production/README.md)
- [Reprise v5.3 — Capture vidéo source avec composition réorganisée](refonte-2026-10-08/v5.3-audited-captures/README.md)
- [Reprise v5.4 — Texte dynamique avec éditeur, scène verticale et inspecteur](refonte-2026-10-08/v5.4-audited-dynamic-text/README.md)
- [Reprise v5.5 — Paroles et transcription en poste de revue à trois zones](refonte-2026-10-08/v5.5-audited-speech/README.md)
- [Reprise v5.6 — Pipeline audio Audacity avec source, prises et décisions](refonte-2026-10-08/v5.6-audited-audacity/README.md)
- [Pipeline audio Audacity — refonte implémentée et comparatif natif avant/après panneau masqué/ouvert — 23 octobre 2026](audacity-workflow-redesign-2026-10-23/README.md)
- [Reprise v5.7 — Transitions CapCut en console d’audit et de préparation](refonte-2026-10-08/v5.7-audited-capcut/README.md)
- [Reprise v5.8 — Quiz vidéo avec script, aperçu structurel et séquence](refonte-2026-10-08/v5.8-audited-quiz-video/README.md)
- [Reprise v5.9 — Animation des captures CapCut en poste de travail trois zones](refonte-2026-10-08/v5.9-frame-animation-studio/README.md)
- [Reprise v5.10 — Conversion des légendes CapCut en parcours de contrôle](refonte-2026-10-08/v5.10-caption-conversion-console/README.md)
- [Reprise v5.11 — Assemblage Vidéo A + Vidéo B en atelier de comparaison](refonte-2026-10-08/v5.11-comparison-edit-suite/README.md)
- [Reprise v5.12 — Motion Studio avec bibliothèque, scène centrale et inspecteur](refonte-2026-10-08/v5.12-motion-canvas/README.md)
- [Reprise v5.13 — Atelier HyperFrames avec catalogue, fiche, storyboard et contrôle](refonte-2026-10-08/v5.13-hyperframes-workshop/README.md)
- [Reprise v5.14 — Compilation rapide avec états actif et projectless corrigés](refonte-2026-10-08/v5.14-compilation-control/README.md)
- [Reprise v5.15 — Variations visuelles en poste de travail médias et surveillance](refonte-2026-10-08/v5.15-visual-variation-workbench/README.md)
- [Reprise v5.16 — Classification des médias en registre et filtres](refonte-2026-10-08/v5.16-media-catalog-studio/README.md)
- [Reprise v5.17 — Dossiers et prompts en atelier documentaire, import et notes protégées](refonte-2026-10-08/v5.17-dossier-studio/README.md)
- [Reprise v5.18 — Scripts agents en catalogue, précontrôle et suivi des commandes natives](refonte-2026-10-08/v5.18-agent-script-ops/README.md)
- [Reprise v5.19 — Registre des projets, création gardée et import natif](refonte-2026-10-08/v5.19-project-control/README.md)
- [Reprise v5.24 — Opérations et résultats en journal et inspecteur natifs](refonte-2026-10-08/v5.20-operations-desk/README.md)
- [Reprise v5.21 — Nouvelle production en catalogue, brief gardé et revue de plan](refonte-2026-10-08/v5.21-production-flow/README.md)
- [Reprise v5.22 — Paramètres réorganisés avec contrôles vérifiés](refonte-2026-10-08/v5.22-verified-preferences/README.md)
- [Reprise v5.23 — Accueil agents en centre de pilotage projectless](refonte-2026-10-08/v5.23-agent-control-room/README.md)
- [Reprise v5.25 — Compilation rapide, garde et atelier d’inspection initiale](refonte-2026-10-08/v5.14-compilation-control/README.md)
- [Reprise v5.26 — Vectorize en atelier de ressources, aperçu et inspecteur](refonte-2026-10-08/v5.26-vectorize-canvas-workspace/README.md)
- [Proposition v4 — accueil seulement, shell insuffisamment distinct](refonte-2026-10-08/v4-production-board/README.md)
- [Galerie v3 — historique, shell insuffisamment distinct](refonte-2026-10-08/v3-command-workbench/README.md)

- [Galerie initiale native et web — archivée/rejetée](refonte-2026-10-08/GALLERY.md)
- [Audit des écarts entre captures et maquettes](refonte-2026-10-08/COMPARISON-AUDIT.md)
- [Spécification initiale — gate suspendu jusqu’à la reprise fidèle](refonte-2026-10-08/implementation-spec.md)
- [Accueil natif initial — maquette rejetée](refonte-2026-10-08/native/home.png)
- [Accueil web `/tools` initial — maquette rejetée](refonte-2026-10-08/web/dashboard-setup.png)

### Reprise fidèle v2 — travail en cours

Les huit premiers états ont été reconstruits depuis les captures natives et les propriétaires de contrôles. Cette tranche montre l’accueil avec le projet actif, le navigateur docké/agrandi, le Terminal à droite/en bas, Ports, l’infobulle du rail, la récupération de `/tools` et le profil de production « Explication de données ». **Elle reste une étape de fidélité, pas la refonte finale** : l’audit relève que le shell et le découpage de l’accueil restent trop proches de l’existant. Les autres pages de destination, les modules et toutes les routes web restent à maquetter avant l’implémentation.

- [Galerie v2 et preuves](refonte-2026-10-08/source-faithful-v2/README.md)
- [Accueil v2 avec projet actif et Terminal](refonte-2026-10-08/source-faithful-v2/native/home-active-terminal-right.png)
- [Navigateur v2 agrandi](refonte-2026-10-08/source-faithful-v2/native/browser-expanded.png)
- [Ports v2 dans le panneau inférieur](refonte-2026-10-08/source-faithful-v2/native/terminal-bottom-ports.png)
- [Nouvelle production v2 · profil données](refonte-2026-10-08/source-faithful-v2/native/production-profile-data.png)
- [Capture diagnostique actuelle de Paroles et transcription](refonte-2026-10-08/observations/build-current/speech-current.png)

Les images générées sont des propositions de structure, pas des captures de l’application. Les captures `*-current.png` associées documentent le build observé. La direction antérieure et les brouillons rejetés ci-dessous restent archivés à titre d’historique.

Direction antérieure : retravailler la présentation de l’interface native en conservant les écrans métier existants. Le retour utilisateur du 3 octobre 2026 juge la proposition visuelle peu jolie et peu professionnelle. Ces images historiques sont des références de conception, pas une description du code actuel.

## Ajustement ciblé — commandes du terminal — 8 octobre 2026

![Panneau Terminal avec actions iconographiques et sans commandes de position](refonte-2026-10-08/native/terminal-controls.svg)

La capture utilisateur du panneau Terminal sert de référence d’écran. Cette proposition retire les boutons de position du bandeau, garde le choix de position dans les préférences, et remplace les libellés d’action par des icônes avec infobulles françaises au survol. L’état illustré est une session PowerShell active.

- [Spécification et correspondance icône/action](refonte-2026-10-08/observations/terminal-controls.md)
- [Référence UI/UX canonique](../../native/track-content-desktop/docs/interface-ui-ux-reference.md)

## Ajustement ciblé — rail de navigation — 8 octobre 2026

![Rail de navigation réduit aux icônes avec l’infobulle « Projets » au survol](refonte-2026-10-08/native/navigation-rail-icons.svg)

La capture du build précédant cette modification sert de base. Le rail conserve ses destinations et leurs icônes, mais n’affiche plus les noms en permanence; le libellé apparaît dans une infobulle au survol. Le panneau de navigation voisin garde ses textes.

- [Spécification et correspondance icône/destination](refonte-2026-10-08/observations/navigation-rail-icons.md)
- [Référence UI/UX canonique](../../native/track-content-desktop/docs/interface-ui-ux-reference.md)

## Ordre du rail de navigation — 11 octobre 2026

À la demande de l’utilisateur, « Bibliothèque des modules et ressources » passe en première position au-dessus d’Accueil agents. La proposition pré-code conserve l’accueil sélectionné, les autres destinations dans leur ordre existant et Paramètres après le séparateur final. La [capture live, la maquette et la spécification](navigation-rail-order-2026-10-11/README.md) documentent la correspondance avec le code et les points d’acceptation. Le changement est implémenté et compilé; la [capture live post-build](navigation-rail-order-2026-10-11/after-live.png) confirme la nouvelle séquence dans la fenêtre Windows.

## Itération 2 — shell demandé

![Accueil avec barre de menu, onglets et trois icônes](02-shell-menus-onglets-brouillon.png)

**Exploration visuelle antérieure — à retravailler.** Conserver les éléments de shell et le contenu pour analyse; revoir la composition et la direction graphique. La navigation textuelle et les modules doivent rester accessibles dans le panneau adjacent. L’icône Paramètres ne doit pas suggérer une page déjà conçue.

- [Brief et règles proposées pour les onglets](02-shell-menus-onglets-brief.md)
- [Itération précédente : accueil sans menu ni onglets](01-accueil-brouillon-pour-revue.png)
- [Analyse UI/UX complète](../../native/track-content-desktop/docs/interface-ui-ux-reference.md)

## Référence utilisateur à auditer — 3 octobre 2026

![Proposition utilisateur conservée comme inventaire, apparence rejetée](03-interface-proposition-utilisateur.png)

**À utiliser comme référence de contenu, avec son apparence à retravailler.** L’image est conservée pour vérifier les options, libellés et contenus à préserver lors d’une nouvelle maquette.

## Première génération — accueil — 3 octobre 2026

![Première génération de l’accueil Track Content Desktop](04-accueil-premiere-generation.png)

**Statut :** premier brouillon généré avec l’outil intégré imagegen; pas encore revu par l’utilisateur ni transposé dans l’application. La hiérarchie est plus nette et les éléments de shell sont présents. Point à corriger à la prochaine passe : le CTA de création est répété (`Créer un plan agent` puis `Préparer un plan agent`). L’image utilisateur `03-interface-proposition-utilisateur.png` a servi de référence de contenu et de navigation, pas de style. Le prompt exact est conservé ci-dessous; le prompt maître et les règles de revue sont dans la [référence UI/UX](../../native/track-content-desktop/docs/interface-ui-ux-reference.md).

### Prompt exact utilisé

```text
Use case: ui-mockup
Asset type: first high-fidelity desktop application mockup for review
Primary request: redesign the supplied Track Content Desktop home screen as a polished, calm, professional native Windows application. Image 1 is a content and navigation reference only; do not imitate its styling. Preserve the established shell elements and real labels, while improving hierarchy, contrast, spacing, and action priority.
Composition: 16:10 desktop window, native Windows title bar, compact menu row with exactly “File”, “Edit”, “View”, “Help”, then three app tabs: “Accueil agents” selected, “Projets et import”, “Nouvelle production”. Left icon rail has exactly three labeled items: “Accueil”, “Projet”, “Paramètres”. Next to it, a distinct readable navigation panel with “TRACK CONTENT”, existing destinations “Accueil agents”, “Projets et import”, “Importer les projets”, “Nouvelle production”, “Opérations et résultats”, “Sites et médias”, a search field “Rechercher un module ou une ressource…”, then grouped module links. Show some exact module labels clearly, including “Paroles et transcription”, “Capture vidéo source”, “Nettoyage voix off”, “Pipeline audio Audacity”, “Transitions CapCut”, “Motion”, “Texte dynamique”, “Quiz vidéo”, “Scripts agents”, “Dossiers et prompts”; keep remaining modules accessible lower in the scroll list, without duplicating a full module-card catalog on the home screen.
Main home content: heading “Espace de production des agents”, short subtitle. A compact project context panel marked “DÉMONSTRATION” showing “Diagnostic natif — Fixture synthétique”, “projectId gui-fixture”, “draftId CapCut : GUI-FIXTURE-DRAFT”, with IDs in subdued secondary text. One unmistakable solid blue primary button “Créer un plan agent”. Other existing actions “Projets et import”, “Voir les exécutions”, “Consulter les ressources stickman”, “Actualiser le suivi” appear as quieter secondary actions, not five equal outline buttons. Section “Pilotage agent” has aligned cards “Plan et tâches” with an honest empty state and one next action, and “Exécutions récentes” with “0 exécution(s) de scripts · 0 active(s)” and “Aucune exécution de script récente”. Below, “Échecs et validations à reprendre” has a calm empty state, no fake alert.
Style: professional software-product design, clear typography similar to Segoe UI, generous consistent spacing, restrained neutral surfaces, background #F5F7FA, white cards, dark readable text #111827, secondary text #4B5563, subtle borders #E2E8F0, one blue accent #2563EB used mainly for the primary action, clear active navigation, consistent simple line icons, low visual noise. Preserve exact labels as written.
Constraints: desktop application, not a website or browser. Keep menu closed. Do not add an AI chat, recent-files panel, timeline editor, invented settings page, fictional metrics, extra navigation destinations, extra projects, or new modules. Do not use pale lavender text, cyan outlines around every control, oversized empty card grids, duplicated module catalogs, dense tiny copy, or decorative gradients. No logos or watermark beyond the simple existing app name.
```

## Brouillons rejetés

Les trois premières images sont conservées comme archive, mais rejetées comme propositions produit. Elles ajoutaient notamment un chat IA et des vues ou commandes hypothétiques. Ne pas les utiliser comme référence visuelle ni comme base de génération.

- [01-accueil.png](brouillons-non-valides/01-accueil.png)
- [02-chat-et-suggestions.png](brouillons-non-valides/02-chat-et-suggestions.png)
- [03-nouvelle-production.png](brouillons-non-valides/03-nouvelle-production.png)

## Audit Sites — état d’erreur des favoris — 8 octobre 2026

La proposition [load-error-state.svg](sites-favorites-audit-2026-10-08/load-error-state.svg) garde la navigation disponible lorsque le stockage des favoris échoue, conserve l’erreur visible, propose une nouvelle tentative et suspend l’édition pour préserver les données. Voir le [brief et la correspondance des contrôles](sites-favorites-audit-2026-10-08/brief.md). Cette image propose un état d’erreur; la preuve de rendu courant vient d’une capture du build natif.

La capture native du gestionnaire a montré que les glyphes `↑` et `↓` de réorganisation sont rendus comme des carrés vides sur ce poste. La proposition [manager-order-controls.svg](sites-favorites-audit-2026-10-08/manager-order-controls.svg) les remplace par **Monter** et **Descendre**, en conservant l’ordre et les autres commandes. Voir le [brief de correction](sites-favorites-audit-2026-10-08/manager-order-controls.md).

Cette correction est appliquée et vérifiée dans la [capture native du gestionnaire corrigé](../../work/sites-favorites-audit-2026-10-08/favorites-manager-corrected.png). Le rapport d’[audit Sites et favoris](../../native/track-content-desktop/docs/desktop-hybrid-validation.md) contient aussi les captures de l’écran normal et de l’erreur de stockage.

## Panneau commun repositionnable — 11 octobre 2026

Les maquettes [en bas et à droite](unified-work-panel-2026-10-11/README.md) rassemblent les onglets Terminal, Journal, Ports et Sortie avec les vues conditionnelles Navigateur, Aperçu vidéo et Média. Les captures utilisateur ont été conservées comme référence de contenu et d’état; les maquettes montrent le même contenu et les mêmes sessions dans les deux positions.

La [proposition Accueil du panneau](unified-work-panel-2026-10-11/panel-launcher-spec.md) remplace la rangée d’onglets par un sélecteur adjacent au bouton `+` conservé. Le nouvel accueil classe les vues d’après leur usage local, ouvre l’activité récente existante et résume les compteurs réels du tableau de bord.

## Raccourcis du panneau commun — 11 octobre 2026

La [spécification et les captures avant/après](work-panel-dock-shortcuts-2026-10-11/README.md) retirent le libellé **Panneau** et le menu **Position**, puis ajoutent une icône de dock inférieur à côté de l’icône droite. Les captures du build vérifient les deux orientations dans l’atelier natif et Outils web.

## Accueil et onglets multiples du panneau commun — 11 octobre 2026

La [spécification, les maquettes corrigées et les captures post-build](work-panel-multi-tabs-2026-10-11/README.md) montrent **Accueil seul au démarrage**, puis Navigateur ouvert explicitement. Navigateur vient en premier après Accueil; Terminal, Journal, Ports et Sortie restent fermés jusqu’à une demande. Les onglets ouverts conservent leur état et leur activité en arrière-plan jusqu’à leur fermeture. Les captures contrôlent les deux docks, le thème sombre et le panneau droit à largeur minimale.

## HyperFrames Studio intégré — 12 octobre 2026

La [proposition pré-code](hyperframes-studio-embed-2026-10-12/README.md) ajoute une destination native qui embarque http://localhost:3002/. Elle inclut l’état connecté et l’état hors ligne; le contenu d’éditeur montré est synthétique et ne reprend pas la composition locale observée.



## Studio de montage — proposition pré-code — 11 octobre 2026

La proposition [Studio de revue 1280 × 820](studio-de-montage-2026-10-11/README.md) et sa [spécification d’implémentation](studio-de-montage-2026-10-11/implementation-spec.md) ajoutent le panneau de commentaires à droite et la troisième section du logiciel. Le projet, le rendu et la remarque montrés sont des données synthétiques étiquetées. La capture native avant proposition est conservée pour vérifier le shell.

## Chevauchement du Studio et du panneau inférieur — 12 octobre 2026

La [correction du chevauchement](studio-de-montage-2026-10-11/bottom-panel-overlap-2026-10-12/README.md) conserve le lecteur et la timeline au-dessus du panneau partagé même quand Accueil est ouvert en bas. Elle inclut un mockup pré-code, le diagnostic de la cause, les détails d’implémentation et une capture post-build de l’état vide.

## Sélecteur de projet du Studio — 12 octobre 2026

La [correction du menu recouvert par le lecteur](studio-project-picker-overlay-2026-10-12/README.md) garde la liste de projets au premier plan. Le WebView2 ne s’affiche pas à vide et se masque temporairement quand le popup est ouvert.

## Studio de montage — proposition d’éditeur multipiste — 12 octobre 2026

La comparaison avec les captures HyperFrames et le code du Studio actuel est consignée dans [la proposition Compositions/Assets](studio-de-montage-pro-2026-10-12/README.md). Les maquettes montrent aussi l’état Rendus conservé et la largeur compacte. Les séquences, médias, clips, statuts et remarques sont synthétiques. **Compositions, Assets, montage multipiste et export de timeline sont proposés et non implémentés**; les décisions de données et de moteur figurent dans la [spécification](studio-de-montage-pro-2026-10-12/implementation-spec.md).

## Planche en modal gauche et revue de frame par défaut — 14 octobre 2026

La [proposition, son implémentation, ses captures et la correction d’emprise au-dessus du dock navigateur](studio-design-board-left-modal-2026-10-14/README.md) gardent le contenu de **Frames de conception** dans un modal pleine largeur de la colonne Studio, fermé par clic extérieur. **Frame sélectionnée** devient la vue de départ. Les cartes proposent 1, 6 ou 12 colonnes avec repli responsive. `studio_reveal design` ouvre le modal; `studio_reveal frame` le ferme et affiche la revue.

## Ancrage du panneau dans les studios — 13 octobre 2026

La [proposition d’état](studio-panel-dock-2026-10-13/README.md) sélectionne l’icône du panneau à droite et désactive l’icône du dock inférieur dans **Studio de montage** et **HyperFrames Studio**. Elle inclut les captures avant/après du build diagnostique et note l’écart entre la capture utilisateur et l’état du code courant.

## Refonte ciblée des écrans natifs — 13 octobre 2026

La refonte initialement inachevée de `refonte-2026-10-08` est reprise avec l’inventaire des fonctionnalités présentes le 13 octobre. Le périmètre comprend **Illustration — Vectoriser une illustration**, **Paramètres et informations** et **Nouvelle production**. La proposition, les correspondances code/capture, le build final et les huit captures de validation à 1600 × 1000 et 980 × 680 sont dans [le dossier de refonte](native-redesign-2026-10-13/README.md). Le rail, les onglets, l’application React et les autres écrans sont hors périmètre.

## Navigateur par défaut dans le panneau — 14 octobre 2026

La [spécification, les maquettes et la capture post-build](work-panel-browser-default-2026-10-14/README.md) retirent l’onglet **Accueil** du dock et ouvrent **Navigateur** comme vue initiale. La capture utilisateur est conservée comme baseline; un état vide est prévu après la fermeture de toutes les vues.

## Page d’accueil du Navigateur — 14 octobre 2026

La [demande et la cible approuvée](browser-homepage-startup-2026-10-14/README.md) remplacent l’écran sans page par une ouverture automatique du Navigateur sur sa page d’accueil. Le panneau Flow et les onglets verticaux restent en place.

## Sessions navigateur isolées — proposition pré-code — 14 octobre 2026

La [maquette, le profil historique par défaut et le plan de validation](browser-multi-account-sessions-2026-10-14/README.md) ajoutent des contextes CEF nommés persistants, des pages identifiées par session et une action pour rouvrir la même URL dans un autre compte. Les labels montrés sont synthétiques; la capture compacte reste à confirmer dans une fenêtre CEF.

## Refonte visuelle du Navigateur Chromium — proposition à valider — 14 octobre 2026

La [capture live, la proposition imagegen et la spécification de la refonte](browser-chromium-redesign-2026-10-14/README.md) conservent les contrôles natifs Chromium et l’état réel de Screen::Browser. Seul le chrome Track Content est redessiné; aucune modification Rust n’a été faite avant la validation.

## Refonte visuelle du Navigateur Chromium — V2 — 14 octobre 2026

Après comparaison, la V1 a été jugée insuffisamment distincte : elle conservait le même en-tête horizontal et le même rail sous l’en-tête. La [V2](browser-chromium-redesign-v2-2026-10-14/README.md) déplace l’identité dans un rail pleine hauteur, mais la revue a relevé son rail trop large, l’absence du sélecteur Personnel et un avertissement trop court. Elle est remplacée avant validation.

## Refonte visuelle du Navigateur Chromium — V3 — 14 octobre 2026

La [V3](browser-chromium-redesign-v3-2026-10-14/README.md) part de la capture live et du code actuel : rail lin de 220 px, session Personnel, deux pages Google, nouvelle hiérarchie aubergine/corail, bande Flow dédiée, CEF réel encadré et avertissement pleine largeur. L’utilisateur a accepté cette direction puis demandé des onglets plus compacts. La [V4](browser-chromium-redesign-v4-2026-10-14/README.md) affine leur densité; aucun changement Rust n’a été fait.

## Onglets compacts du Navigateur Chromium — V4 — 14 octobre 2026

Après acceptation de la direction V3, l’utilisateur a demandé des onglets moins volumineux. La [V4](browser-chromium-redesign-v4-2026-10-14/README.md) réduit leur hauteur de 62 à 38 px, supprime l’adresse et la session répétée dans la ligne, et garde le titre, le badge de session et les actions de l’onglet actif. Cette variante pré-code attend la validation de la densité.

## Icônes seules dans le bandeau Flow — 15 octobre 2026

La demande utilisateur remplace **Sélectionner les médias**, **Importer (N)** et **Favoris** par des boutons à icône seule dans le plein écran **Navigateur**. La [capture de référence, la maquette SVG et la spécification](browser-icon-only-media-actions-2026-10-15/README.md) conservent le contexte, l’ordre et les actions. Le compteur exact reste disponible dans l’infobulle d’import; le dock compact et le panneau Sites ne changent pas.

## Raccords plein cadre de la surface Chromium — 15 octobre 2026

La [capture annotée, la maquette déterministe et la spécification](browser-surface-seams-2026-10-15/README.md) documentent le viewport CEF plein cadre du Navigateur. Le premier build diagnostic (`a231f7bb21526598f2e7e81286777f5b5ad508205bf3c7c829f4a166fc8c822a`) avait supprimé les retraits latéraux et inférieur, mais la capture de suivi [montre encore une bande claire de 14 px sous le bandeau](browser-surface-seams-2026-10-15/followup-user-capture-top-gap.png). La hauteur minimale du conteneur egui vide en était la cause. Le correctif conditionne maintenant cette réserve aux statuts visibles; le build diagnostic compile (`53c06ceedb0119e6eed90f225221cd240a5f75b1350bd3d66c2e06f921b83e92`). La maquette [du raccord supérieur](browser-surface-seams-2026-10-15/proposed-top-seam-detail.png) illustre la bande supprimée. Le framebuffer post-build ne contient pas les pixels du navigateur enfant CEF.

## Actions de l’onglet compact — 15 octobre 2026

Le [retour utilisateur, la capture propre et annotée, la maquette avant/après, la capture egui post-build et la spécification](browser-tab-row-actions-2026-10-15/README.md) signalent les commandes `…` et `×` de la page sélectionnée. La proposition augmente leur contraste et leur cible à 25 px, en conservant la ligne compacte et les deux actions existantes.

## Sélecteur de projet Flow — 15 octobre 2026

La [capture annotée, la comparaison avant/après et la spécification](browser-project-picker-contrast-2026-10-15/README.md) ciblent le bouton « Choisir un projet » dans le bandeau sombre. Un fond lin, un libellé aubergine et un contour net rendent son action lisible.

## Rail Navigateur en overlay dans le panneau droit — 15 octobre 2026

La [maquette pré-code, la spécification, le build et les captures de l’overlay](right-dock-navigator-overlay-2026-10-15/README.md) gardent Sessions et Onglets derrière une icône du bandeau Flow. Le dock fermé donne toute la largeur au navigateur; l’overlay masque le moteur navigateur actif (CEF ou WebView2 classique) et se ferme après une action de sélection ou d’onglet.

## Raccord du Studio de montage et du Navigateur — 16 octobre 2026

La [revue, les maquettes, la spécification, le build et les captures post-build](editing-studio-divider-2026-10-16/README.md) documentent le raccord du Studio de montage et du dock Navigateur. Le Studio couvre maintenant ses marges extérieures supérieure, gauche et inférieure ainsi que la marge du séparateur; un filet unique délimite le panneau et garde le retour teal au redimensionnement.

## Parcours de validation et commentaires facultatifs — 16 octobre 2026

**Parcours historique :** la [revue, les maquettes, l’ancienne implémentation et ses captures](studio-flow-guidance-2026-10-16/README.md) expliquent l’approbation de la planche et son ancien passage vers la conversation **Agents**, retiré le 28 octobre. Le retour sur une frame reste facultatif; l’approbation ne lance pas le rendu. Le nouveau partage de contexte local figure dans [Partager un instant ou une sélection](agent-context-share-2026-10-28/README.md).

## Studio de montage — Texte/Audio — exploration rejetée — 19 octobre 2026

La première exploration [Texte/Audio](studio-text-audio-2026-10-19/README.md) a été rejetée par l’utilisateur : elle transformait la vue en lanceur de modules existants au lieu d’un espace de montage. Le code du lanceur et son routage ont été retirés. Les maquettes et captures de cette exploration sont conservées comme archive rejetée, pas comme référence de conception. La capture baseline reste une preuve de l’ancien écran **Frame sélectionnée**; l’audit actuel et les limites du modèle sont dans la référence canonique du Studio.

## Studio de montage — réorganisation interne — 19 octobre 2026

La [réorganisation des modules existants](studio-structure-refactor-2026-10-19/README.md) retire la dépendance circulaire entre le coordinateur et les composants de revue, sépare la revue vidéo, le playhead, la rédaction des commentaires, les workers et la revue des frames, puis centralise les couleurs du Studio. L’interface n’a pas changé : les captures diagnostiques avant/après du même état projectless sont pixel pour pixel identiques. Les accès synchrones aux stores depuis les callbacks restent explicitement ouverts dans L15c/L15d.

## Studio de montage — Composition Texte/Audio — implémentation du 19 octobre 2026

L’[espace Composition](studio-text-audio-composition-2026-10-19/README.md) est intégré au Studio : une Composition persistée regroupe les clips vidéo, texte et audio; l’aperçu PixiJS/WebGL 2 et la Timeline partagent leur playhead; l’export H.264 avec muxage AAC importe le MP4 dans **Rendus** sans quitter l’écran. La [spécification annotée](studio-text-audio-composition-2026-10-19/implementation-spec.md) consigne les capacités réelles, leurs limites et les écarts avec les maquettes. Le build `gui-diagnostics` a été capturé et examiné avec une Composition synthétique à 1920 × 1028 et 980 × 780; une capture de **Frame sélectionnée** confirme le bouton de planche dans son panneau. Cette revue confirme le cadrage egui et la Timeline visible; le framebuffer n’inclut pas les pixels du lecteur WebView2, dont la lecture live et l’export bout en bout restent à qualifier.
# Voix · Nettoyage et narration — refonte de l’écran — 20 octobre 2026

La [maquette et la spécification](voice-narration-redesign-2026-10-20/README.md) remettent en hiérarchie la revue partagée, le flux voix et l’éditeur Edge TTS. La disposition adaptative et l’éditeur TTS sont implémentés dans le code source; la compilation reste bloquée par des erreurs dans d’autres modules du worktree, donc aucune capture post-build n’est revendiquée. La première sortie ImageGen demeure une exploration rejetée; la maquette finale conserve les textes, valeurs, contrôles numériques et états désactivés du module.

### Nouvelle proposition visuelle — 21 octobre 2026

La [refonte et sa spécification](voice-narration-refonte-2026-10-21/README.md) repartent des captures récentes qui montrent aussi les deux profils, l’accordéon de nettoyage avancé et la partie basse de la page. Trois maquettes SVG/PNG couvrent la revue chargée, l’erreur de session et l’historique vide. Le code Rust n’a pas été modifié : `agent-control status` indique qu’aucune fenêtre Desktop n’est ouverte et les captures n’identifient pas leur build.

## Studio de montage — stabilité de la mise en page — 20 octobre 2026

La [revue vidéo, la maquette et le suivi du 21 octobre](studio-stable-status-slot-2026-10-20/README.md) documentent l’échec de la première réservation et sa correction par un rectangle explicitement alloué. Le test reproduit l’échec avant correction puis passe; le binaire reconstruit et ouvert garde les mêmes coordonnées sur 26 captures des quatre vues du Studio.

## Contrôles de contexte dans Outils web — 21 octobre 2026

La [maquette composite et la spécification](tools-tab-context-controls-2026-10-21/README.md) placent **Espace**, le sélecteur de projet et **+** avant les onglets de `Screen::Tools`, comme dans la capture source utilisateur. Le sélecteur **Espace** existant est déplacé depuis le bandeau sombre pour n’apparaître qu’une fois. Les captures utilisateur ne donnent pas l’identité du build; `agent-control` n’a pas trouvé de fenêtre active. La validation visuelle post-build reste à faire.

## Voix — nouvelle refonte visuelle — 22 octobre 2026

La [première tentative](voice-narration-refonte-2026-10-22/README.md) retire la carte **Contexte Desktop**, mais garde l’ancienne paire profils à gauche / TTS à droite. L’utilisateur a jugé cette modification insuffisante sur la structure; ses captures restent archivées comme preuve de l’ancienne disposition.

La [réorganisation de l’atelier](voice-workbench-organisation-2026-10-22/README.md) place la revue puis l’éditeur TTS pleine largeur, et regroupe les tâches d’enregistrement local dans une rangée dédiée sous le TTS. La maquette déterministe montre cette proposition sur le shell natif réel. Le code source a été réorganisé; faute de créneau du scheduler CEF, la nouvelle version n’a pas encore de capture native post-build.

## HyperFrames Studio — commandes de navigation et démarrage — 22 octobre 2026

La [maquette et sa spécification](hyperframes-studio-controls-2026-10-22/README.md) reprennent l’état hors ligne fourni par l’utilisateur et ajoutent `<-`, `->`, `↻` et « Démarrer ». Le bouton de démarrage initialise l’espace HyperFrames vide du projet actif s’il manque, puis lance le CLI embarqué. La capture source ne porte pas d’identifiant de build; la comparaison pré-code était statique. La fenêtre native du build Debug a ensuite été capturée à 1280 × 820 avec le dock partagé visible; elle a révélé des carrés à la place des flèches Unicode. Le code et la maquette emploient désormais l’ASCII. La capture live après ce correctif reste à faire, car une autre fenêtre garde le binaire Debug chargé et le scheduler partagé était occupé par une compilation CEF.

## Audit des écrans natifs sans refonte — 22 octobre 2026

L’[inventaire avec preuves visuelles](ui-ux-audit-2026-10-22/README.md) classe les écrans sans refonte appliquée, ceux repris partiellement et les surfaces déjà refondues. Quatre planches regroupent les captures diagnostiques archivées et indiquent leur date; elles ne prétendent pas être des captures live du build du 22 octobre.

## Texte dynamique — comparaison avant/après — 23 octobre 2026

La [réorganisation responsive et sa preuve live en quatre états](dynamic-text-layout-redesign-2026-10-23/README.md) montrent l’écran avant/après, panneau droit masqué puis affiché. La version après est compilée et capturée depuis le bundle actif; les maquettes pré-code restent archivées séparément.
## Captures vidéo — réorganisation implémentée, avant/après — 23 octobre 2026

La [comparaison avant/après avec captures live du bundle reconstruit](capture-video-source-refonte-2026-10-23/README.md) montre le module Captures vidéo, panneau droit masqué puis visible. Source, Réglages et Lancement sont réunis dans une surface responsive; l’erreur et l’action d’historique passent en haut; les outils sont regroupés en bas.

## Convertir les légendes CapCut — disposition implémentée et preuves live — 23 octobre 2026

> Archive : cette disposition documente l’ancien écran autonome `reuse`, retiré en novembre 2026. Voir l’entrée du 22 novembre en tête de ce registre pour l’intégration dans le Studio et son bilan de validation.

La [preuve visuelle en quatre états](caption-conversion-redesign-2026-10-23/README.md) montre les captures natives avant/après du bundle compilé, avec le panneau droit masqué puis affiché. L’écran `reuse` aligne le contexte, les actions et le résultat en trois colonnes quand l’espace le permet; le dock rétréci les empile et place les actions côte à côte. Le pied de page conserve l’inventaire fermé et déplace le bouton de copie sous celui-ci à largeur étroite. Aucun bouton métier n’a été déclenché.

## Motion web ↔ Motion natif — convergence des 53 séquences et 123 templates — 24 octobre 2026

L’[audit comparatif et ses maquettes](motion-convergence-2026-10-24/README.md) recensent les deux catalogues natifs, les écarts de parcours/rendu/données et les portes à fermer avant de retirer Motion web. Le build final a une capture post-build du mode Séquences; Templates garde son baseline live et une proposition statique compacte, avec son reflow principal encore ouvert.

## Studio de montage — création automatique de piste au glisser-déposer — 26 octobre 2026

La [proposition et sa fiche d’implémentation](studio-timeline-auto-tracks-2026-10-26/README.md) montrent la rangée provisoire pendant le glisser puis la piste et le clip après dépôt. Le build final et le déplacement natif d’un clip vidéo/texte entre rangées génériques sont vérifiés; les captures r46–r48 sont dans la [preuve d’audit](studio-timeline-auto-tracks-2026-10-26/audit-evidence/README.md). Le dépôt de média sur la rangée de création et son scroll vertical restent à qualifier en fenêtre.

## Atelier Texte & audio — implémentation et audit — 27 octobre 2026

La [fiche du Studio, les maquettes et les preuves post-build](studio-text-audio-workbench-2026-10-27/README.md) documentent la vue intégrée après Timeline. Les captures natives large et compacte et les limites de la preuve finale sont dans le [rapport post-build](studio-text-audio-workbench-2026-10-27/post-build/audit-2026-10-27/README.md).

## Studio de montage — visibilité des vues — 27 octobre 2026

Le bouton checklist de l’en-tête ouvre **Montage vidéo**, **Frame sélectionnée**, **Lecteur vidéo** et **Timeline**. Une vue est masquée automatiquement après vérification réussie si elle ne contient aucun asset pertinent; l’utilisateur peut la réactiver ou la masquer manuellement. Les choix sont propres au projet, temporaires à la session Desktop et effaçables avec **Rétablir les règles automatiques**. La [fiche et les captures](studio-view-visibility-2026-10-27/README.md) consignent la conception, le build natif et les preuves visuelles.

## Studio de montage — en-tête compact — 27 octobre 2026

La [fiche de conception et les captures avant/après](studio-header-compact-2026-10-27/README.md) consignent l’en-tête sur une ligne dès 1400 points disponibles, les quatre contrôles conservés et le gain visuel de 30 points. Le build `gui-diagnostics` final passe; la capture utilise une fixture vide et ne vérifie pas le reflow d’une timeline remplie.

## Studio de montage — reflow responsive des composants — 28 octobre 2026

La [fiche responsive et la maquette complète](global-project-panel-2026-10-28/responsive-1274x819/README.md) replient Projets sous 1510 points egui lorsque le dock droit est visible, et conservent les vues et panneaux du Studio. À la largeur visée, la maquette inclut Séquences/Médias, l’aperçu, l’Inspecteur, la timeline multipiste et le CEF. Sous 920 points de centre Studio, les panneaux à colonnes se réorganisent verticalement et restent scrollables. La fiche distingue les 1274 × 819 pixels physiques de la capture du viewport logique. Le build et la capture post-changement restent à qualifier.

Les [trois états du dock et leur fiche](responsive-dock-2026-10-28/README.md) prolongent la même capture côté surface embarquée : une seule négociation pour toutes les écrans (le dock cède sa largeur préférée, puis tient son plancher de 330 avant que le centre passe sous le sien), les largeurs calculées à 1274, 1280, 1350, 1510 et 1680 points, et la mesure réelle du bandeau `/tools` à 330 px CSS — 109 px de marque dans 100 px, sous le bouton **Outils** — corrigée par une ellipse dans `app/globals.css`, re-mesurée après correctif à 6 px de dégagement (bord droit 158 contre 164). Les maquettes reconstruisent le chrome Chromium et conservent les captures réelles de `/tools` à 330 et 360 px. Trois frames egui natives de cette build mesurent en plus le dock rendu : 500 points à 1280 × 820 sur Accueil et Sites, et 330 points à 980 × 820 là où la branche précédente laissait 386 points au dock et 258 au centre.

## Studio de montage — section Messages du Studio — 29 octobre 2026

La [maquette, la spécification et les captures de référence](studio-message-center-2026-10-29/README.md) documentent le déplacement des statuts de rendu sous l’icône Contexte actif. L’icône porte une pastille et un point d’exclamation en cas d’erreur; la carte inline du rendu et sa copie de progression dans Texte & audio sont retirées. Le statut est lié à son projet d’origine et une tentative de rendu rejetée ne remplace pas un rendu en cours. La capture native post-build reste à obtenir.

## Studio de montage — barre projet, navigation et actions intégrées — 29 octobre 2026

La [capture de référence, les maquettes large/compacte et les preuves natives post-build](studio-toolbar-merge-2026-10-29/navigation-inline/README.md) reprennent l’ordre voulu : identité du projet, onglets visibles, sélecteur de composition, sauvegarde et actions communes. Montage vidéo tient sur une rangée dès 1440 points utiles; en compact, les onglets restent sur la première rangée et le sélecteur/action sur la seconde. Le menu de composition réutilise le contrôle existant et n’est pas dupliqué dans le panneau Montage.

## Studio de montage — commandes de piste et audit — 29 octobre 2026

La [fiche fonctionnelle, la proposition pré-code et le suivi des vérifications](studio-track-controls-2026-10-29/README.md) documentent le repère générique, le verrou, la visibilité, la sourdine et le menu d’actions. Le code relie maintenant ces commandes à l’état sauvegardé de la composition, au moteur d’aperçu et à l’export. Les résultats automatisés et les limites de capture native sont consignés dans la fiche.

## Deux éditeurs synchronisés — 30 octobre 2026

[Contrat, maquettes et première implémentation](studio-dual-editors-2026-10-30/README.md) : Montage vidéo possède un ordre narratif explicite qui reflow les débuts des clips, tandis que Timeline conserve les calques et le placement libre; les overlays liés suivent leur plan. Les deux vues partagent la composition canonique. Les captures post-build 1920 × 1028 du bundle `5bcfb5ce` sont dans `studio-dual-editors-2026-10-30/implementation-5bcfb5ce/`. Les limites restantes — règles d’ancrage plus riches, états indépendants des éditeurs, journal d’opérations et qualification interactive — sont consignées dans la fiche.

## Terminal système par défaut — 3 novembre 2026

La [baseline, la proposition, la capture finale et la spécification](terminal-default-shell-2026-11-03/README.md) retirent le choix PowerShell/cmd.exe du Terminal intégré. Le bouton **+** crée directement une session avec `COMSPEC` sous Windows ou `$SHELL` sous Linux; le build diagnostique final affiche `cmd.exe` et conserve le cadre du bouton.

## Studio de montage — Visuels du script — V1 intégrée — 3–4 novembre 2026

La [fiche et le contrat](studio-illustration-script-2026-11-03/README.md) documentent la V1 intégrée : préparation manuelle, timeline autonome, recherche contrôlée et transfert unitaire vers une composition choisie du même projet. Les pistes restent temporelles; reçus, recherches et statuts restent dans les inspecteurs/historiques. Montage vidéo, Timeline et Frames gardent leurs propres frontières. Les captures du bundle diagnostique courant sont conservées à [1280 × 820 — Script](studio-illustration-script-2026-11-03/postbuild-final3-2026-11-04-script-wide/editing-studio-script-visuals.png), [980 × 780 — Timeline dédiée](studio-illustration-script-2026-11-03/postbuild-final3-2026-11-04-timeline-compact/editing-studio-script-visuals-compact.png) et [1600 × 1000 — Transfert](studio-illustration-script-2026-11-03/postbuild-final3-2026-11-04-transfer-tall/editing-studio-script-visuals-compact.png), avec leurs [manifestes, revue et limites](studio-illustration-script-2026-11-03/postbuild-final3-2026-11-04.md). Elles proviennent d’une fixture synthétique et ne valident pas les interactions réelles. Frames reste exclue du transfert V1.

## Paroles et transcription — classement natif dans Montage vidéo — 4 novembre 2026

L’option est accessible depuis l’Inspecteur de Montage vidéo après sélection d’un clip. Elle analyse la source et la portion du clip, puis classe la parole en trois catégories : **Parole · personne visible**, **Parole · aucune personne détectée** et **Reste**. Les segments restent révisables; les pistes sont créées cachées et le clip original reste intact. Le parcours est local et n’utilise pas CapCut.

La [fiche comparative, l’audit et la capture live du bouton](speech-classification-2026-11-04/README.md) documentent les cas limites, les corrections, les vérifications et les limites de la preuve.

## Timeline — vitesse vidéo et coupe des pauses — implémentation du 4 novembre 2026

La [fiche, les maquettes et les états de revue](studio-timeline-speed-pauses-2026-11-04/README.md) distinguent les silences des hésitations parlées. L’Inspecteur vidéo expose la vitesse 0,25×–4× et sa durée recalculée; les captures finales montrent valeur et préréglages sans défilement. Dans Timeline et Montage vidéo, l’analyse locale propose des plages à revoir, des sélections en masse et un accès au début de chaque plage. L’analyse peut être annulée; une suppression complète du clip exige une confirmation. Les coupes appliquées restent une seule opération annulable avec ripple. Les séquences, pistes verrouillées et traitements audio dont le minutage serait affecté sont bloqués. Quatre captures diagnostiques finales couvrent les clips audio et vidéo dans les deux vues.

## Studio de montage — remplissage vertical des rangées de timeline — 4 novembre 2026

La [fiche, les captures utilisateur, les maquettes et les preuves post-build](studio-timeline-height-fill-2026-11-04/README.md) documentent le vide sous les pistes de **Montage vidéo**. Le [suivi complémentaire](studio-timeline-height-fill-2026-11-04/followup-views.md) étend la même adaptation à **Timeline** et **Texte & audio**. Les rangées existantes occupent la hauteur utile, avec défilement si nécessaire; aucune piste n’est ajoutée. Le build diagnostique consolidé montre les trois vues en large et en compact.

## Montage vidéo — Formats 16:9 / 9:16 et adaptation vidéo — 5 novembre 2026

La [fiche du format de sortie](studio-aspect-ratio-2026-11-05/README.md) regroupe les maquettes déterministes du choix à la création et des menus d’aperçu. La [capture live et la comparaison d’interface](studio-video-format-toggle-2026-11-05/README.md) conservent le contexte de la demande. Le format règle le canevas et la sortie finale; **Ajuster** conserve l’image entière et **Remplir** recadre sans l’étirer. L’Inspecteur garde les réglages de position et d’échelle par clip.

## Montage vidéo — intégration d’OpenToonz — 5 novembre 2026

La [maquette, le parcours implémenté et les limites de validation](opentoonz-studio-integration-2026-11-05/README.md) ajoutent une carte OpenToonz dans **Montage vidéo → Médias**. Le rendu conserve la séquence PNG et assemble un WebM VP9 avec canal alpha décodable; l’import le place comme clip unique sur une piste **Personnage** au-dessus du décor. La capture post-build de Médias est diagnostique et synthétique; le fond transparent n’a pas été testé visuellement.

## Studio de montage — retrait de la rangée globale — 6 novembre 2026

La [fiche, la proposition pré-code et les captures diagnostiques post-build](studio-workspace-strip-cleanup-2026-11-06/README.md) masquent la rangée d’onglets globale dans le Studio Windows. Elles consignent aussi le bouton de partage retiré de l’Inspecteur de **Montage vidéo**, les vérifications compactes, le retour des onglets sur l’Accueil et les limites liées à la capture utilisateur.

## Studio Audio — unification du parcours TTS — 10 novembre 2026

La [fiche d’analyse, les quatre états de maquette et les limites de vérification](audio-tts-generation-2026-11-09/README.md#9-unification-du-parcours-tts--demande-du-10-novembre-2026) remplacent les deux étapes visibles par un formulaire unique : texte complet, extrait de test facultatif, choix de voix et réglages partagés. Les validations distinctes sont conservées; une audition approuvée débloque la narration complète, qui doit être écoutée et approuvée avant insertion. Le résultat d’un test vocal est explicitement exclu de l’insertion timeline.

## Studio Audio — rushs candidats directement sur la timeline — 15 novembre 2026

La [fiche d’audit, les corrections, les vérifications et les quatre captures diagnostiques](audio-timeline-candidate-2026-11-15/README.md) documentent l’insertion automatique des voix Edge/Gemini comme rushs candidats sur la piste **Voix** commune à Audio et Montage vidéo. Les clips ont une waveform, un style ambre, des actions de validation/régénération/rejet/solo et des métadonnées de production. Les captures sont synthétiques; les interactions réelles et les appels fournisseurs ne sont pas couverts.

## Studio de montage — retrait confirmé de la rangée globale — 11 novembre 2026

La demande actuelle remplace le rétablissement de navigation du 8 novembre : masquer seulement la rangée **Studio de montage / Accueil agents / Navigateur / +** sur Windows quand le Studio est actif. La barre de titre et son menu **Affichage**, les panneaux locaux et la rangée globale hors Studio restent. La décision, la comparaison avec la capture live, la maquette ciblée et les contrôles attendus sont consignés dans [la fiche de suivi](studio-workspace-strip-cleanup-2026-11-06/README.md#suivi--demande-confirmée-du-11-novembre-2026).

## Habillage B-roll — 22 novembre 2026

[Maquettes, audit correctif et preuves du ruban timeline](studio-broll-timeline-2026-11-21/README.md) : défaut de plage pendant la lecture corrigé, build diagnostic réussi, quatre captures post-build inspectées en états prêt/vide aux viewports 1280 × 820 et 980 × 680; limites d’interaction et du lecteur consignées.

## Studio de montage — Comparaison — 24 novembre 2026

[Capture live pré-code, maquettes large/compacte et menu Médias, spécification et audit](studio-reference-comparison-2026-11-24/README.md) : aperçu Montage à gauche, un à quatre lecteurs de référence à droite et timeline Composition permanente en bas; le catalogue unifie `01_sources/references/` et les vidéos de Composition.

## Frame sélectionnée — commentaires sous l’aperçu — 24 novembre 2026

[Capture utilisateur, baselines diagnostiques, maquettes large/compacte et spécification](frame-comments-relocation-2026-11-24/README.md) : aperçu et commentaires regroupés à gauche, planche conservée à droite en large; pile défilable avec barre et repère d’orientation en compact.

L’implémentation est vérifiée par build diagnostique isolé, un test ciblé du breakpoint et trois captures post-correction — 1920 × 1028, 1280 × 820 et 980 × 680 — sur fixture vide synthétique. Le seuil compact est de 1000 points de largeur utile ou 480 de hauteur; l’inspection et les limites sont dans la même fiche.
