# Tri du logiciel — première tranche

## Seconde analyse approfondie — révision 2 du plan

À la demande de l'utilisateur, nouvelle lecture du code et contre-analyse indépendante; modification documentaire uniquement. Le [plan produit](../../native/track-content-desktop/docs/product-simplification.md) contient désormais 16 constats qualifiés, une matrice des responsabilités, un arbitrage des retraits par capacité, sept lots et seize scénarios d'acceptation proposés. Les références S01–S22 donnent les sources et repères de ligne. Aucun nouveau test, build, rendu, manipulation de production ou vérification visuelle effectué; `agent-control status` retourne toujours `running: false`.

Corrections du premier diagnostic : le renderer PixiJS/WebGL 2/WebCodecs et son runner **existent dans les sources actuelles**; leur qualification dans cette révision reste à établir. La note moteur du 19 octobre disant le runner absent est historique. Le statut natif « partiel » ne justifie pas de conserver chaque action web; le retrait doit se décider action par action. Le contrat HyperFrames Studio par projet ne se limite pas aux réalisations historiques. Le classement de deux outils sous Historique laisse d'autres outils courants utiliser HyperFrames.

Constats prioritaires établis statiquement : exception `media` manquante dans le filtrage amont malgré une liaison CapCut facultative annoncée en aval; cartes confondant projet présent et draft lié; reset IndexedDB comptant comme supprimés les cas bloqués/erreurs. Risques et limites distingués : absence d'accusé de prise en charge dans la conversation, messages globaux, garde de cible live optionnelle, reprise par PID et reçu incomplet après fin de session. Les protections déjà corrigées ou présentes (persistance dans `try`, contexte versionné, contrats de tâches, scheduler) sont conservées explicitement.

La nouvelle priorité est vérité des capacités et confiance dans les états, consolidation du moteur existant, continuité créative et reprise; le rangement natif et les retraits viennent selon les preuves par action. L'analyse n'implémente pas ces lots et ne transforme pas les scénarios proposés en validations acquises.

Validation documentaire de la révision 2 : liens locaux existants, blocs Markdown équilibrés, 16 constats / 7 lots / 16 cas proposés / 22 références contrôlés par script; `git diff --check` réussi. Contre-relecture indépendante : aucun finding critique relevé, avec les limites statiques de l'audit maintenues.

## Demande et faits

L'utilisateur demande de concentrer Track Content sur la création vidéo assistée par agent : retirer le superflu, arbitrer natif/web, relier les éléments et renforcer stabilité et coopération. Deux audits complémentaires en lecture seule ont confronté navigation web, routeur natif et catalogue de capacités. Le routeur déclare 13 destinations; le catalogue web 19 outils. `tool_catalog.rs::execution_status` annonce des adaptateurs natifs partiels : aucun équivalent web complet n'a été démontré remplaçable.

`node native/track-content-desktop/agent-control.mjs status` retourne `running: false`, sans session. Pas de capture actuelle du binaire; aucun changement UI Rust ni revendication de parité visuelle. Les exigences de capture/maquette avant code natif du skill `native-ui-ux-motion` restent applicables.

## Cause de friction observée dans le code

Les outils HyperFrames restent exposés comme choix ordinaires de création alors que la politique moteur les réserve à l'historique. Les fonctions techniques d'export stockage, de santé et de réinitialisation occupent le parcours de la vue d'ensemble. Il s'agit de constats de structure; aucune durée perdue n'a été mesurée.

## Changement appliqué

Dans les trois composants `studio-shell-configuration.tsx`, `studio-shell-navigation.tsx` et `studio-tools-dashboard.tsx` :

- conserver le catalogue complet pour les routes; distinguer les deux outils historiques;
- navigation desktop/mobile avec Historique repliable, ouvert pour une route historique active; sélecteur avec groupes;
- dashboard avec missions courantes puis Historique et Maintenance;
- santé/export accessibles sans projet, réinitialisation toujours conditionnée à la présence d'un projet;
- prérequis, stockage, exécution et données inchangés.

Les anciens éditeurs ne deviennent pas des lecteurs : la restriction de cette tranche porte sur leur présentation, pas sur une interdiction technique de créer. Aucun moteur ni écran n'a été physiquement supprimé.

## Décisions et prévention

Le [plan produit](../../native/track-content-desktop/docs/product-simplification.md) possède la matrice des décisions et l'ordre d'exécution. Il propose notamment de regrouper Import dans Projets, les références dans les ressources, et de qualifier les connexions source–tâche–résultat ainsi que les changements de projet avant tout retrait web. L'inventaire UI existant contient un pointeur vers ce plan; aucun inventaire concurrent n'est créé.

Ne pas confondre présence d'un formulaire et remplacement qualifié. Le contrat de test existant du cockpit distingue maintenant les 17 cartes courantes des 2 outils historiques, avec conservation des 19 identifiants.

## Validation

- `pnpm run typecheck` : réussite.
- `node --test tests/tools-cockpit-contract.test.mjs` : 9 réussites, 0 échec.
- ESLint ciblé sur les trois composants : aucun diagnostic; commande terminée. `git diff --check` : réussite (avertissement Git de normalisation LF/CRLF du test seulement).
- Revue React statique : aucun nouvel état partagé, fetch, effet ou accès au stockage; disclosure HTML et boutons/sélecteur existants conservés.
- Contre-revue indépendante du diff : aucun défaut bloquant identifié. Les panneaux sous Maintenance restent montés et le polling de santé continue quand le groupe est fermé; aucun gain de performances n'est revendiqué.
- Pas de build ni déploiement, pas de qualification visuelle web/native. Stabilité du parcours complet, clavier en fenêtre et synchronisation entre surfaces restent à vérifier.


## Tranche suivante — politique commune d’ouverture

Correction de F03/F04 : exigence `none/project/capcut` dans le catalogue partagé, utilisée par shell et dashboard. Média accessible avec projet sans CapCut; cartes et raccourci principal cohérents; gardes CapCut conservées. Tests politique + cockpit : 11/11. Aucun retrait natif ni validation visuelle. Voir la section « Tranche appliquée — règles d’accès communes » du plan produit. Préserver les changements Historique/Maintenance antérieurs.


## Analyse approfondie suivante — révision 3

Demande : nouvelle analyse plus complète, après la correction d’ouverture Média/CapCut. Trois audits complémentaires indépendants en lecture seule (parcours, doublons natif/web, reprise), suivis de vérifications directes des frontières déterminantes. Le plan produit reste l’autorité des décisions; il conserve la révision 2 comme base historique et distingue F03/F04 corrigés en source.

Nouveaux faits : titre exact ressaisi dans le brief; sources entrées par chemin; résultat JSON du plan distinct d’une version vidéo, avec API de présentation déjà disponible; contexte `status` des scripts résolu de nouveau à chaque consultation; logs persistés limités à 500 lignes. Risque prioritaire : le reset « caches » cible aussi IndexedDB contenant brouillons et sauvegardes en attente, sans précontrôle de synchronisation. Aucune perte n’a été reproduite et aucune donnée utilisateur n’a été effacée.

Nuances conservées : fermeture de fenêtre Desktop seule ne prouve pas l’indisponibilité de l’endpoint web/session/D1; absence de module Rust `motion-hyperframes` ne prouve pas un lien cassé dans la WebView; attendre l’inscription d’un enfant ne suffit pas à supprimer toute course après spawn. Retraits recommandés par action et parcours, sans suppression globale de module certifiée.

Validation de cette passe : `agent-control status` retourne `running:false`, `sessions:[]`; lecture source, relecture critique et contrôle documentaire. Aucun build, test, rendu ou scénario en fenêtre lancé; les 11 tests/typecheck précédents restent datés de leur tranche. Aucun changement applicatif, dossier de production ou identité modifié. Actualisation de la référence UI sans nouvelle preuve visuelle.

## Tranche native appliquée — simplification de Projets et du brief

Retrait du raccourci Importer du rail natif, avec accès conservé par Fichier et route agent; ajout d’un panneau **Données existantes** fermé par défaut qui ouvre l’écran d’import sans lancer la migration. Le brief reprend le titre du registre canonique et n’affiche plus un second bloc projet ni le champ titre redondant. Le worker revalide `Info.md`, l’identité, le titre et l’archivage avant sauvegarde. Aucun import ni fichier de production n’a été modifié.

Build diagnostic final : bundle `74c25e7cfe5ccb2ea1a9e4ec97b59260a40a1fd24df9f801bc8ec578769703ac`; SHA-256 de l’exécutable `c040be0d3d9d158a72aab9225b14c67a4be43f2fe67bc54c183d5b13b8795b5f`. Captures post-build et empreintes dans [la fiche de preuve UI](../../design/native-desktop-mockups/product-simplification-2026-10-24/README.md). Revue visuelle indépendante sans finding fonctionnel. Aucun test exécuté; le pont agent reste en erreur et les pixels WebView ne sont pas capturés.
