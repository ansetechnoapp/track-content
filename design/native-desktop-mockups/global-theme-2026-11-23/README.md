# Thème global de l’interface — 23 novembre 2026

## Objectif

Le réglage **Clair / Sombre / Automatique** décrit un thème unique pour toute l’application native. La barre de titre dessinée par l’application, les onglets, la navigation, les écrans ordinaires, le dock partagé et le Studio doivent lire le même choix.

## Proposition visuelle

La baseline montre les Paramètres en clair tandis que la barre d’application et la navigation restent sombres. Les deux propositions ci-dessous illustrent le même écran avec une palette globale claire puis sombre :

| Clair | Sombre |
|---|---|
| ![Interface entière en mode clair](proposals/settings-global-light.png) | ![Interface entière en mode sombre](proposals/settings-global-dark.png) |

Ces propositions sont des **diagnostics synthétiques**, obtenus par recoloration déterministe de la capture de référence. Elles montrent l’objectif de cohérence; elles ne sont pas des captures de l’application implémentée.

## Règles visuelles

- Le thème global contrôle les fonds de fenêtre, panneaux, barres, entrées, séparateurs, textes, états de survol et sélections.
- Les surfaces peintes manuellement dans le Studio utilisent les mêmes rôles de palette que les widgets egui.
- Les teintes de clips et de marqueurs restent distinctes par sens, avec des variantes adaptées au contraste du thème.
- Les pixels de média et de prévisualisation représentent le contenu de l’utilisateur et gardent leurs couleurs propres.
- **Automatique** suit le thème système via egui.

## Résultats de l’audit

L’audit a trouvé quelques exceptions dans le Studio : en mode clair, certaines pistes peintes à la main conservaient des fonds sombres; un titre de carte restait blanc; plusieurs états d’erreur, de validation et de sélection gardaient une palette réservée au mode sombre. Ces surfaces lisent maintenant les mêmes rôles de couleur que le reste de l’application. Les aperçus vidéo et les pixels des médias restent inchangés.

## Implémentation et preuves

Voir la [spécification](implementation-spec.md) et les [captures vérifiées en clair et en sombre](implementation-captures-audit-final-v2/). Elles couvrent Paramètres, Studio, Visuels du script, B-roll et Audio; leurs manifestes portent le même SHA-256 du binaire et confirment que les révisions de fixture sont restées inchangées. Le bundle est diagnostique et n’est pas activé.
