# Accueil agents v5.23 — centre de pilotage

## Périmètre observé

Cette proposition concerne uniquement l’écran **Accueil agents natif egui** et sa composition dans la coque Desktop courante. Elle ne redessine pas le contenu React de `/tools`; celui-ci n’est ni chargé ni modifié.

- [Capture fraîche du build courant, projectless](../observations/build-current/home-current-v523-projectless.png)
- [Maquette projectless v5.23](native/home-projectless-control-room.png)
- [Capture native après implémentation](../observations/build-current/home-current-v523-final.png)
- [Notes code–capture–maquette](implementation-notes.md)
- [Manifeste et empreintes](../observations/build-current/home-current-v523-manifest.json)

La capture est en 1600 × 1000, thème Automatique/Windows clair, densité Standard, sans projet actif. Le profil et la racine projet sont synthétiques et sous `%TEMP%`. Les quatre métriques sont à zéro; le plan, les exécutions et les validations sont vides. Aucun plan, run, résultat ou média n’est créé.

## Refonte appliquée

L’accueil devient un tableau de pilotage à trois zones de travail : **Plan et tâches**, **Exécutions récentes** et **Échecs et validations à reprendre**. Les métriques réelles apparaissent dans quatre cellules lisibles entre le contexte projet et les zones de travail. La commande de plan reste désactivée sans projet. Les quatre raccourcis actuels restent disponibles.

La coque capture son état réel : menu et onglets natifs, rail de destinations actif sur Accueil, Atelier natif, Outils web et commandes des panneaux. La page garde les textes projectless du code; aucun identifiant, résultat ni avertissement n’est inventé.

La capture post-build confirme le rendu en 1600 × 1000 : la bande projet et les quatre tuiles occupent la largeur, les trois panneaux ont une hauteur cohérente, et les messages vides restent lisibles. Le bouton `Créer un plan agent` reste désactivé sans projet. Le rendu de la coque native Outils web et de ses docks reste visible; l’interface métier React `/tools` n’est pas incluse.

## Mouvement

Les métriques se mettent à jour avec les données reçues; elles n’animent pas des comptes estimés. L’ouverture d’une destination conserve la transition native existante. Les changements d’état de plan, d’exécution et de reprise doivent arriver depuis leurs données réelles, avec un accent bref sur le panneau concerné; aucune animation ne retarde le contenu ou une commande.
