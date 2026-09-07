# Refonte mobile responsive du shell studio — 6 septembre 2026

## Contexte

- Projet Track Content Studio, shell unifié de la route `/studio`, après réception de captures montrant une vue Outils non responsive puis une maquette mobile cible.
- Correction appliquée le 6 septembre 2026, sans achat, service externe ni nouvelle dépendance.

## Symptôme observé

- À faible largeur, le shell conservait une navigation latérale dense et le sous-menu Outils pouvait imposer une largeur supérieure au viewport.
- La capture fournie ne contenait pas d’instruction à exécuter : elle servait de preuve visuelle du débordement.

## Cause confirmée

- Le shell partagé exposait encore la sidebar et ses règles de navigation desktop dans le flux mobile.
- Des règles responsive successives se chevauchaient ; certaines conservaient des largeurs minimales et un ruban horizontal pour les outils.

## Résolution

- Ajout d’une barre mobile compacte dans `app/components/unified-studio-shell.tsx` : marque, contexte actif, menu clavier avec fermeture après navigation, Échap ou clic extérieur, et réutilisation des environnements/outils existants.
- La sidebar desktop est masquée sous 760 px ; les six environnements et cinq outils sont accessibles dans une grille de menu mobile sans largeur forcée ni `overflow-x`.
- Recomposition mobile de `app/components/video-comparison-builder.tsx` : carte projet conservée dans le shell, statut et actions tactiles, six étapes verticales avec une seule étape ouverte, contrôles détaillés conservés, avertissement de droits et carte de sécurité locale.
- Consolidation de la cascade responsive finale dans `app/globals.css` pour les surfaces intégrées, les formulaires, la timeline et les contenus intrinsèquement larges ; aucune barre de navigation horizontale n’est conservée.
- Ajout de contrats dans `tests/studio-navigation-contract.test.mjs` pour le menu compact, les six panneaux et l’absence de scroller horizontal.

## Prévention

- Ne pas utiliser de largeur minimale fixe ni de défilement horizontal pour la navigation principale du shell mobile.
- Toute nouvelle entrée d’outil ou d’environnement doit rester accessible dans le menu compact à 760 px et à 480 px, sans dépasser le viewport.
- Les défilements horizontaux doivent rester limités aux contenus intrinsèquement linéaires, pas aux actions de navigation.

## Validation

- Contrats ciblés (`studio-navigation-contract`, `studio-session`, `video-comparison`) : 26 tests réussis.
- Audit senior global : 152 tests réussis et lint global réussi.
- Navigateur local contrôlé à 375 px, 430 px, 768 px et 1440 px : pas de débordement horizontal ; barre mobile visible à 375/430, sidebar desktop conservée à 768/1440, six accordéons présents et une seule étape visible.
- Menu mobile ouvert puis fermé avec Échap ; navigation vers Production puis vers l’outil Comparaison vérifiée ; gestionnaire de projets ouvert à 375 px sans débordement ; thème sombre activé puis restauré.
- Contrôle runtime sur le build final : contenu rendu, aucun overlay framework, aucune erreur console ; menu avec 11 entrées et bascule d’accordéon confirmés.
- `pnpm exec eslint app/components/unified-studio-shell.tsx app/components/video-comparison-builder.tsx tests/studio-navigation-contract.test.mjs` : réussi.
- `pnpm run lint` : réussi.
- `pnpm run typecheck` : réussi.
- `pnpm run build` : réussi.
- `git diff --check` : réussi.

## Audit senior et corrections automatiques

- Le test de persistance du thème pointait encore l’ancien composant ; il a été raccordé au store partagé sans dupliquer la logique dans le shell.
- Le libellé du contexte mobile a été réduit au nom court de l’environnement (`Production`, `Idée`, `Outils`, etc.) afin d’éviter un titre long dans le bouton compact.
- Les règles responsive shell redondantes ont été supprimées ou consolidées dans la cascade finale ; aucune erreur runtime n’a nécessité une autre correction.

## Limites / risques

- Le serveur de validation a nécessité un proxy local éphémère injectant uniquement l’identité de développement, car le serveur local de production redirige sinon vers une route d’authentification 404 ; aucune donnée externe n’a été transmise.
- Les autres contenus intrinsèquement larges du studio peuvent conserver un défilement interne dédié ; cette correction vise la navigation et les surfaces accessibles depuis le shell mobile.
