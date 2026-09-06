# Navbar contextuelle du studio — 5 septembre 2026

## Contexte

- Refonte du shell du studio après analyse des captures des vues Idée, Production, Opérations, Motion et Atlas.
- Objectif : afficher les actions propres à la page dans une barre de navigation commune, avec un mode clair/sombre réellement commutable, sans achat ni nouvelle dépendance.

## Symptôme observé

- La barre globale ne portait que le projet actif et la synchronisation.
- Les actions de page étaient dispersées dans le contenu : idée active, archives, archivage, liaison à l’arbre, sauvegarde, nouveau projet, comparaison, vues Opérations et contrôles Motion/Atlas.
- Les écrans embarqués pouvaient afficher plusieurs couches de navigation et aucun contrôle clair/sombre commun.
- En mode clair, le shell et les en-têtes étaient clairs mais le workspace Motion restait entièrement sombre, ce qui créait une rupture nette au milieu de la page.

## Cause confirmée

- Chaque composant embarqué possédait ses propres actions et n’avait aucun point d’injection vers le shell.
- Le shell ne distinguait pas la surface active des environnements conservés montés en arrière-plan.
- Les styles partagés n’avaient pas de tokens de thème ni de barre contextuelle dédiée.

## Résolution

- Ajout de `app/components/studio-context-bar.tsx`, un portail qui permet aux composants de conserver leurs handlers métier tout en rendant leurs actions dans `#studio-context-nav`.
- La barre active est filtrée par surface (`idea`, `production`, `operations`, `motion`, `atlas` et outils) ; les surfaces inactives restent invisibles même quand leur composant est monté.
- Déplacement des actions demandées vers la barre : gestion de l’idée, actions Production, vues et sauvegardes Opérations, contrôles principaux Motion et Atlas.
- Ajout d’un bouton clair/sombre persistant dans le shell avec la clé locale `track-content:studio-theme:v1`.
- L’audit de suivi couvre aussi les cinq outils complémentaires : nouveau projet/archives dans `Paroles et transcription`, import et planches dans `Capture vidéo source`, import et nettoyage dans `Nettoyage voix off`, projet/audit/application dans `Transitions CapCut`, sauvegarde/étapes/création CapCut dans `Assembler deux vidéos`.
- Le fallback générique des outils reste visible pendant le chargement différé, puis est masqué dès que la surface réelle du module actif est montée. Les actions affichées dans la navbar appellent les handlers métier existants.
- Lors de l’audit, les contrôles fichier de la navbar ont été ramenés à un seul input caché par module ; les labels contextuels réutilisent cet input au lieu de créer des contrôles concurrents.
- Un pont de thème a été ajouté pour les grands conteneurs et champs des modules Outils afin d’éviter le contraste incohérent entre le shell sombre et des cartes entièrement blanches.
- Les doublons de navigation des composants embarqués sont masqués ; les handlers, routes, données D1, stockage local et formats d’export ne changent pas.
- Après contrôle de la capture Atlas, une régression de hauteur a été corrigée : le shell réserve désormais l’espace vertical restant à l’environnement Atlas et la grille Atlas supprime sa ligne d’en-tête interne masquée. Le comportement mobile reste en hauteur automatique avec son propre minimum lisible.
- Le thème clair de Motion Studio est maintenant appliqué à la coque d’édition, à la bibliothèque, aux contrôles, aux panneaux de timeline et à l’inspecteur via les tokens du shell ; le canvas de prévisualisation peut rester sombre lorsque la palette de la scène le demande.

## Prévention

- Toute nouvelle page du studio doit déclarer une surface contextuelle et placer ses actions de page dans `StudioContextBarSurface`.
- Garder la sidebar pour le parcours global, la barre supérieure pour le projet/statut/thème et la barre contextuelle pour les actions de la page active.
- Ne pas rendre visibles simultanément les actions d’un environnement caché ou présenter une action de navigation comme une validation métier.
- Conserver des contrôles de taille lisible, focalisables au clavier et défilables horizontalement sur petit écran.
- Tout module embarqué doit laisser sa coque suivre les tokens du thème actif ; une direction sombre propre au contenu (par exemple le canvas Motion) doit rester limitée à cette zone de contenu et ne pas recolorer toute la surface de travail.

## Validation

- `pnpm typecheck` : réussi.
- `pnpm lint` : réussi après correction du portail et de l’initialisation du thème.
- `pnpm test` : build réussi et 123 tests réussis.
- `node --test tests/studio-navigation-contract.test.mjs` : 7 tests réussis, dont le contrat de navbar contextuelle et de thème persistant.
- `git diff --check` : réussi.
- Contrôle de correction Atlas : le conteneur actif utilise une chaîne flex pleine hauteur et le workspace ne reste plus limité à la bande de 58 px observée dans la capture.
- Correction du contraste Motion : `pnpm typecheck`, `pnpm lint`, `pnpm test` (build et 123 tests) et `git diff --check` réussis.

## Limites / risques

- Les captures fournies représentaient l’ancien état visuel ; une vérification navigateur sur chaque surface reste utile pour juger les proportions finales et le rendu sur appareil réel. Elle n’a pas été lancée ici, car la demande ne sollicitait pas explicitement un test navigateur.
- Certaines surfaces internes conservent leur direction visuelle propre, notamment Motion sombre et Atlas canvas ; le thème commun porte le shell et les surfaces embarquées principales.
- Le canvas Motion reste volontairement sombre en mode clair lorsqu’une palette sombre est sélectionnée : il s’agit de l’aperçu de la scène, pas d’un résidu de thème du workspace.
- Le portail rend les actions après le montage client du composant actif ; la barre conserve une hauteur réservée pendant cette courte phase.
- Les zones métier gardent certains contrôles détaillés utiles dans le contenu ; la navbar centralise les actions de niveau page sans supprimer les contrôles d’édition fine.

## Complément — application des barres par surface

### Contexte

- Application de la proposition issue des captures réelles aux dix barres contextuelles correspondantes, le 5 septembre 2026.

### Résolution

- Idée active : sélection, archives, nouvelle idée et archivage/restauration dans le menu secondaire.
- Production : relation d’idée, comparaison, production/validation et sauvegarde D1 regroupées par priorité.
- Opérations : retour Production, onglets Cockpit/Matrice/Validation, liaison, export et pack CapCut regroupés.
- Motion Studio : preset et format conservés, prévisualisation/export mis en avant, import/export de configuration dans le menu.
- Canvas Atlas : outils d’édition, historique, zoom, recherche et partage visibles ; réinitialisation des liens déplacée dans le menu dangereux.
- Paroles, Capture vidéo source et Nettoyage voix : projet ou fichier actif lisible, puis actions principales organisées en étapes import → traitement ; pour Nettoyage voix, l’état du fichier ou du moteur est séparé dans la zone droite.
- Capture libre : le compteur de cartes reste à gauche et le groupe Nouvelle carte/filtres/corbeille/export est séparé dans la zone droite, avec le même fallback pendant le chargement.
- Transitions CapCut : projet, audit, avertissement d’alignement, action Appliquer conditionnée par le garde-fou et retrait dans le menu ; un espace extensible pousse le bloc critique et le menu dans l’angle droit sur grand écran.
- Assembler deux vidéos : statut d’enregistrement, progression 7/8, actions du montage et stepper des six étapes dans une seconde ligne ; un espace extensible sépare explicitement le contexte des actions finales.
- Le CSS partagé supprime le débordement horizontal global, autorise le retour à la ligne et passe les workflows linéaires en empilement lisible sous 760 px.

### Validation complémentaire

- `pnpm run build` : réussi après l’application des dix variantes.
- `pnpm exec eslint app/components/capcut-control-room.tsx` : réussi après l’ajout de l’espace extensible avant les actions finales.
- `pnpm exec eslint app/components/video-comparison-builder.tsx app/components/voice-polish-panel.tsx` et `pnpm run build` : réussis après la séparation des actions et états des deux barres supplémentaires.
- `pnpm run build`, `pnpm exec eslint app/components/unified-studio-shell.tsx` et `git diff --check` : réussis après la séparation de Capture libre.
- ESLint ciblé sur la barre partagée et les composants modifiés : réussi.
- Contrôles navigateur réalisés sur Capture vidéo, Nettoyage voix, Paroles, Motion Studio, Atlas et Transitions CapCut ; menus, étapes et états bloqués observés.
- Les routes Idée, Production, Opérations et Comparaison restent dépendantes du chargement de l’état projet ; sur une session fraîche, l’endpoint de workspace a renvoyé zéro projet et les vues sont restées en chargement. Cela n’empêche pas le build, et les handlers métier existants ont été conservés.

### Limites / risques

- `pnpm run typecheck` et le lint global remontent encore des erreurs préexistantes dans `app/server/idea-draft-service.ts` et `app/components/idea-drafts-inbox.tsx`; elles sont hors du périmètre de cette refonte des barres.
