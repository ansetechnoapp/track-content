# Sélecteur global et propagation de l’identité

Demande du 23 octobre 2026 : sélecteur global accessible sur tous les écrans, même identité appliquée partout et dans les WebViews. Travail assisté par un agent GPT-6 Luna, effort maximal, chargé de l’audit et du pont React.

## Constats

- Les 14 variantes de `Screen` passent par le shell. `Tools` rend son sélecteur dans `tab_bar`; les autres surfaces natives le rendent dans `top_toolbar`, sauf `Browser`, qui retournait avant son rendu.
- Une fenêtre du binaire debug préexistant a été ouverte et capturée via `agent-control.mjs`. Les captures [Navigateur](../../design/native-desktop-mockups/global-project-selector-2026-10-23/browser-before.png) et [Accueil](../../design/native-desktop-mockups/global-project-selector-2026-10-23/home-header-reference.png) confirment cette différence. Elles ne prouvent pas le nouveau code, et l’identité exacte de compilation du binaire antérieur n’est pas exposée.
- `tools_web_workspace.rs` ne transmettait aucune identité à `/tools`. Le workspace React, la route et la session navigateur pouvaient donc diverger du shell.
- Le CLI HyperFrames embarqué expose un seul dossier par serveur, avec son identité dans `/__hyperframes_config`; réutiliser un serveur fixe sur 3002 ne prouvait pas qu’il appartenait au projet actif.
- `pnpm run project:registry-audit` a réussi : 11 dossiers/projets, 10 actifs, 1 archivé, projections D1/Desktop concordantes et 10 brouillons CapCut référencés.

## Modifications source

- Navigateur : ajout du composant sélecteur existant dans une rangée supérieure; activation via la procédure commune. Maquette composée et revue avant cette modification, [notes et image](../../design/native-desktop-mockups/global-project-selector-2026-10-23/README.md). Les popups masquent les enfants CEF/WebView pour rester accessibles.
- Outils web : snapshot natif `__TRACK_CONTENT_DESKTOP_PROJECT_CONTEXT__`, événement `track-content:desktop-project-context`, enveloppe versionnée avec session/requête/révision et identité exacte. Publication initiale, changements et rechargements; ready/ack via IPC borné à l’origine Tools autorisée. Les accusés obsolètes ne confirment pas la sélection actuelle; le document reste masqué sans confirmation, avec erreur native après 25 secondes.
- React conserve le choix dans sa route Redux et ses mécanismes de session existants. Il vérifie projet, titre, archive, propriétaire et liaison CapCut; il bloque les sélections concurrentes et le rendu de l’ancien contexte pendant la transition. Aucun projet de remplacement implicite.
- HyperFrames : serveur distinct par dossier canonique, contrôle du dossier réellement servi, ouverture automatique de l’espace existant et création uniquement via Démarrer. Un changement détache la vue précédente et abandonne ses réponses asynchrones; aucun ancien service n’est arrêté.
- Le Studio de montage, les modules et Sites utilisent déjà le projet du shell; les jobs conservent leur identité d’origine. Les préférences globales, catalogues de projets et pages externes demeurent des surfaces globales : leur contexte cible Track Content suit la sélection, sans modifier les comptes des sites tiers.

## Validation et état de livraison

Revue statique (dont checklist React) et formatage Rust ciblé réalisés; `git diff --check` ciblé réussit. L’agent a exécuté `node --experimental-strip-types --test tests/tools-desktop-project-context.test.ts` : **3/3** (parseur d’enveloppe et format des accusés, sans React ni WebView réelle). L’audit du registre est réussi. La revue croisée a trouvé puis corrigé le passage d’un `projectId` vide au panneau Dossiers sous contrôle Desktop. Le contrôle Cargo a attendu le bail partagé sans compiler, puis son attente a été arrêtée après la décision utilisateur **« Laisser CEF finir et différer la validation »**. Le build CEF durable PID 11380, enfant 23364, réserve 8 threads via `build:cef-codecs`. Aucun contournement du scheduler ni arrêt de CEF.

Le nouveau binaire n’a pas été construit ni installé. Les essais de synchronisation et la revue visuelle post-compilation sont différés. À reprendre : Cargo check/build, contrôles client appropriés, puis fenêtre réelle sur chaque destination et module, sélections A→B→A, ouverture/rechargement/retour Tools, erreurs d’identité, état sans projet, changement pendant opération et isolation des deux espaces HyperFrames. Vérifier que chaque requête/résultat et import garde son `projectId`, et que le popup du sélecteur reste utilisable au-dessus de chaque moteur intégré. Ne pas déclarer la synchronisation complète validée avant ces essais.
