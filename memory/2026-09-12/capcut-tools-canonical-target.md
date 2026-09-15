# Verrouillage de la cible CapCut dans `/tools`

## Contexte

Le 12 septembre 2026, l’audit des captures de l’interface a porté sur le passage du gestionnaire de projets vers les outils CapCut, en particulier l’animation des captures, la conversion des légendes et Paroles & humains.

## Symptôme observé

Après avoir choisi un projet CapCut dans le gestionnaire, un outil affichait encore un second sélecteur avec tous les brouillons locaux. Un identifiant `capcutDraftId` présent dans l’URL pouvait alors remplacer visuellement la cible liée au projet Studio. Le bouton « Changer de source » de Paroles & humains permettait également de quitter le brouillon lié.

## Cause confirmée

`StudioRoute.capcutDraftId` servait à la fois d’identifiant de liaison canonique et de sélection temporaire de source. Le shell transmettait donc parfois `route.capcutDraftId` avant de vérifier qu’il correspondait à `activeProject.capcutDrafts[0]`. Les composants frame animation, réutilisation et speech exposaient ensuite leur inventaire CapCut complet.

## Résolution

- `/tools` canonise désormais `capcutDraftId` sur l’unique liaison du projet Studio actif et efface un contexte périmé.
- Le contexte transmis aux outils et à Control Room utilise uniquement `currentLinkedDraftId`.
- Frame animation affiche la liaison en lecture seule lorsqu’il est embarqué et refuse toute autre sélection.
- Réutilisation affiche la cible liée en lecture seule et ne transmet plus de changement de brouillon dans `/tools`.
- Paroles & humains verrouille son sélecteur, refuse l’ouverture d’un autre brouillon, masque « Changer de source » et désactive l’import temporaire lorsque la liaison est imposée.
- Une copie créée n’est naviguée comme nouvelle cible qu’après confirmation explicite du remplacement de la liaison ; si la confirmation est refusée, l’outil reste sur la cible canonique.

## Prévention

Dans `/tools`, un outil peut lire ou écrire uniquement sur le `draftId` de la liaison persistante du projet Studio actif. Toute sélection d’un autre projet CapCut doit rester limitée au gestionnaire de liaison explicite, avec contrôle d’unicité et de titre exact avant sauvegarde.

## Validation

- `pnpm exec tsc --noEmit` : réussite.
- Contrats ciblés `content-production-projects`, `tools-cockpit` et `studio-navigation` : 42/42 réussis.
- Suite complète `pnpm test` : build Vinext et 251/251 tests réussis.
- Le service CapCut local reste disponible sur `127.0.0.1:8789` et son inventaire réel a été consulté.
- Contrôle navigateur local réussi sur `/tools` : après ouverture d’un projet lié, frame animation affiche une cible en lecture seule ; Paroles & humains affiche un sélecteur désactivé et aucun bouton « Changer de source ».
- L’outil Transitions CapCut embarqué affiche également la cible liée en lecture seule ; son sélecteur secondaire n’est plus rendu.

## Limites / risques

La liaison Studio–CapCut est toujours modifiable depuis le gestionnaire de projets ou par un remplacement confirmé après création d’une copie protégée. La correction verrouille la surface `/tools` ; elle ne supprime pas les projets CapCut locaux et ne modifie pas la route `/studio` déclarée hors périmètre.
