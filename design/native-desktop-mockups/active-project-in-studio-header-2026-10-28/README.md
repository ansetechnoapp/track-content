# Projet actif dans l’en-tête du Studio — 28 octobre 2026

> **Demande appliquée.** La dernière demande reprend les deux repères de la capture annotée : afficher le projet actif dans l’en-tête du Studio et retirer son libellé du bandeau global. La fiche du panneau Projets décrit une autre proposition.

## Demande et état

Dans la capture fournie, l’utilisateur veut voir le projet actif dans l’en-tête du Studio de montage (zone rouge) et retirer son nom du bandeau global (zone jaune). Le projet actif confirmé par `agent-control.mjs status` est **Expérience avec une bouteille Mirinda**; l’instance ouverte utilise encore l’ancien bundle.

La capture après build se trouve dans [capture-binaire-recompilee.png](capture-binaire-recompilee.png). Elle provient du framebuffer du binaire Desktop recompilé, avec un profil de diagnostic isolé et le titre réel du projet. Le contenu du projet et le panneau navigateur CEF ne sont pas chargés dans cette fixture; l’image n’est pas une composition graphique.

## Spécification appliquée

- Dans le Studio Windows, remplacer le titre et le sous-titre de vue par le titre du projet actif, en style de titre egui sur une ligne.
- Lorsque le titre est vide, afficher `Aucun projet actif` dans cette zone.
- Retirer le titre actif du bandeau commun Windows sur Studio, Navigateur et Outils web. Garder les commandes, onglets et sélecteur d’espace; les onglets se rapprochent du sélecteur d’espace quand le titre disparaît.
- Tronquer le titre aux largeurs disponibles et exposer son texte complet au survol; ne pas ajouter de contrôle ni changer la sélection de projet.
- La capture de référence est 1919 × 1032 pixels physiques. Son build et son facteur DPI ne sont pas connus. La disposition reste celle de la capture; le texte de maquette reprend le titre réel montré par cette capture.

## Système visuel et spécification

- Réutiliser la police, le poids, la couleur et les espacements des titres egui du Studio; ne pas introduire de nouveau jeton ou composant visuel.
- Garder les 30 points du bandeau large; le titre actif reprend la même ligne que le titre actuel.
- Le titre utilise le rôle `heading` et les couleurs du thème egui existant.
- Le nom de projet reste une valeur informative, sans interaction. Son infobulle ne remplace pas le titre visible.
- L’en-tête de vue et le sous-titre disparaissent dans le Studio Windows; le nom de l’onglet global « Studio de montage » continue d’identifier la surface.
- Le titre actif ne s’affiche plus dans les bandeaux communs Windows. Le champ de sélection et le panneau Projets conservent leurs comportements actuels.

## Vérification code / capture

Dans `src/app/editing_studio_ui.rs`, le helper Windows `studio_project_heading` affiche `self.shell.project_title`, avec repli « Aucun projet actif », troncature à 420 points et infobulle. Les dispositions compactes et larges appellent ce helper à la place du titre et du sous-titre. `src/app/shell_ui.rs` réserve le sélecteur de projet de la barre globale aux plateformes non-Windows, ce qui retire le libellé jaune du bureau Windows.

Le bundle diagnostique `b9651e7a0d6cfe845211fcf39ea7571012fed7f9558c76c2bd0ff40fd48d114f` a été compilé avec `gui-diagnostics`; empreinte de l’exécutable : `df0cd9e3816dae10b842b4c577e5442cab0bd8caa881a0aa5097439b74c125eb`. La capture fait 1920 × 1028 pixels et son SHA-256 est `CCE08688DCC4C2B79291FFCA6AC2ECC57FDC71F9FFB9511368E9BFC7CE5C0A72`.

Le PNG a été écrit par `--gui-snapshot` puis inspecté visuellement. Le processus de capture a ensuite retourné « Aucune capture framebuffer native reçue dans le délai » malgré le fichier valide; le harnais n’est donc pas marqué comme entièrement réussi. Le raccourci Windows pointe maintenant vers ce bundle. L’instance déjà ouverte n’a pas été forcée à se fermer : le panneau web n’a pas confirmé son enregistrement.

`capture-user.png` conserve la source utilisateur intacte. `proposal-overlay.svg`, `proposal-tabs-strip.png` et [proposition.png](proposition.png) restent les maquettes de référence. Le titre vide et les largeurs compactes sont couverts par le repli et les limites de largeur du code, sans capture dédiée dans cette vérification.
