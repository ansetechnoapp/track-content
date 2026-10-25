# Sélecteur des trois espaces au survol — 24 octobre 2026

**Statut :** implémenté et capturé depuis le build diagnostique final. Les quatre images proposées ont été produites avant le changement du rendu Rust. La seule source Rust modifiée avant ces images est le banc `gui-diagnostics`, pour pouvoir capturer les trois états à partir du même build sans modifier l’interface.

## Demande et interprétation

Dans la capture Navigateur, remplacer le bloc **SOURCES · Navigateur intégré** et sa liste fixe par un sélecteur partagé pour **Navigateur**, **Outils web** et **HyperFrames Studio**. Le sélecteur garde le nom et l’icône de la vue courante. Le survol ouvre les trois choix; le menu reste ouvert tant que le pointeur se trouve sur le sélecteur ou dans les choix. Cliquer une entrée bascule vers cette vue. En quittant la zone, le menu se ferme.

Les captures utilisateur 1 et 2 montrent les anciens écrans principaux Outils et HyperFrames. Le code source actuel les rend comme deux surfaces internes à Navigateur; les états de référence ci-dessous proviennent donc d’un build diagnostique actuel et non de ces deux captures plus anciennes.

## Référence avant modification

Les trois captures `1920 × 1032` ont été prises depuis le même exécutable compilé des sources locales le 24 octobre, avec `--features gui-diagnostics` et un profil isolé sous `%TEMP%`.

| Vue capturée | État de référence |
|---|---|
| Navigateur | Profil Web isolé en cours d’initialisation; aucun projet sélectionné dans la fixture. |
| Outils web | Service `/tools` à vérifier; carte d’attente réelle du composant. |
| HyperFrames Studio | Aucun projet diagnostique; surface en attente. |

![Avant — Navigateur](./baseline/navigator-before.png)

![Avant — Outils web](./baseline/tools-before.png)

![Avant — HyperFrames Studio](./baseline/hyperframes-before.png)

Le framebuffer egui ne contient pas les pixels des fenêtres enfant CEF. La zone centrale blanche du Navigateur et les vues locales capturées ici ne prouvent donc pas le rendu interne du navigateur. Les images sont des états diagnostiques synthétiques et ne représentent pas une session utilisateur réelle.

## Maquettes pré-code

La maquette reprend les captures de référence et compose seulement le rail concerné. Les textes des trois choix sont ceux du code actuel; le pointeur est un repère ajouté dans l’image pour montrer l’état de survol.

### Menu fermé

![Menu fermé — Navigateur](./navigator-selector-closed-proposal.png)

### Menu ouvert au survol dans chaque vue

![Survol — Navigateur](./navigator-selector-hover-proposal.png)

![Survol — Outils web](./tools-selector-hover-proposal.png)

![Survol — HyperFrames Studio](./hyperframes-selector-hover-proposal.png)

## Contrat visuel et interaction

- Le sélecteur remplace les deux éléments fixes en haut du rail Navigateur et la liste fixe des rails Outils/HyperFrames.
- Dans un rail large, le bouton replié affiche l’icône, le nom actif (abrégé seulement si l’espace manque) et un chevron; son info-bulle et son libellé accessible gardent le nom complet. Dans le rail de 44 points, il conserve une icône et le chevron.
- Au survol, un menu au premier plan s’ancre sous le bouton et montre les trois options, leurs sous-titres déjà présents dans le composant, et la sélection courante. Dans le rail compact, les trois icônes restent dans ce rail et leurs info-bulles donnent les noms et descriptions complets.
- Le menu ne pousse pas les contrôles Session et Onglets vers le bas; il se superpose au rail. Il se ferme au premier frame après la sortie du pointeur de l’ensemble bouton + menu.
- Le changement de surface garde le routage `WorkspaceTab::browser(...)`. Il ne démarre pas le serveur Outils et ne crée pas l’espace HyperFrames. Le reçu `saved` qui protège la sortie d’Outils reste en vigueur.
- Ouverture et fermeture au pointeur sont immédiates au prochain frame egui, sans animation décorative. Le clavier peut aussi ouvrir le contrôle avec Entrée/Espace; Échap ferme le menu même si le pointeur est dessus, jusqu’à sortie puis réentrée. Les options restent nommées pour les technologies d’assistance.

Les dimensions et détails d’implémentation sont dans la [spécification](./implementation-spec.md). La [référence UI canonique](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md) distingue captures, proposition et qualification finale.

## Captures natives après implémentation

`cargo build --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop-agent-update --features gui-diagnostics` a réussi. L’exécutable Debug capturé, `native/track-content-desktop/target/debug/track-content-desktop-agent-update.exe`, a le SHA-256 `1CCCD1A0A647FF116926460F42F903EA8D0EB9F05A282236BB951CDA47AA42E9`. Les six snapshots egui `1920 × 1032` ci-dessous proviennent d’un profil `%TEMP%` isolé et utilisent une entrée de pointeur synthétique pour les états ouverts.

| Surface | Menu fermé | Menu ouvert |
|---|---|---|
| Navigateur | [PNG](./post-build-verified/navigator-closed.png) | [PNG](./post-build-verified/navigator-hover.png) |
| Outils web | [PNG](./post-build-verified/tools-closed.png) | [PNG](./post-build-verified/tools-hover.png) |
| HyperFrames Studio | [PNG](./post-build-verified/hyperframes-closed.png) | [PNG](./post-build-verified/hyperframes-hover.png) |

Les captures confirment le contrôle replié et le menu ouvert dans les trois rails, ainsi que la couleur active lisible propre au thème de chaque vue. La revue visuelle indépendante confirme les labels et sous-titres, la lisibilité, l’absence de troncature et la tenue des trois menus dans leurs rails; la première revue a trouvé le contraste prune insuffisant, corrigé avant ces captures ([première passe archivée](./review-pass-1-low-contrast/navigator-hover.png)). La revue de code indépendante n’a trouvé aucun problème restant après corrections du contraste, de la largeur, du rail compact et de l’accès clavier.

Le pointeur synthétique se trouve sur le déclencheur; les images ne démontrent donc pas le transfert réel du pointeur vers une option ni un clic utilisateur. Elles ne couvrent pas la présentation du rail compact. Le framebuffer egui n’inclut pas les pixels de la fenêtre enfant CEF. Ce sont des captures diagnostiques synthétiques, pas la fenêtre de l’utilisateur. Le harnais a écrit les six PNG puis a signalé un délai lors de la fermeture de sa fenêtre; les en-têtes vérifiés sont bien `1920 × 1032`. La compilation a produit 47 avertissements Rust et aucun échec; le `rustfmt --check` ciblé et `git diff --check` ciblé passent. Aucun test automatisé n’a été exécuté.
