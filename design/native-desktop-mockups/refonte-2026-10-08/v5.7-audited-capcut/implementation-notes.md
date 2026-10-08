# Transitions CapCut — console d’audit v5.7

## Références inspectées

- Capture native actuelle : [module-capcut-current-v57.png](../observations/build-current/module-capcut-current-v57.png), 1600 × 1000, thème Auto clair, binaire `gui-diagnostics` SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`. [Manifeste de capture](../observations/build-current/module-capcut-current-v57-manifest.json).
- Écran propriétaire : `native/track-content-desktop/src/app/capcut_ui.rs::capcut_module_screen` et `capcut_templates_workspace`.
- Formulaires et raccourcis natifs : `native/track-content-desktop/src/app/script_ui.rs::render_module_action_form` et `available_script_ids("capcut")` dans `native/track-content-desktop/src/tool_catalog.rs`.
- État : `native/track-content-desktop/src/app/app_state.rs::CapCutUiState`.
- Maquette comparée : [ancienne proposition v5](../v5-focus-workspace/native/module-capcut.png).

La capture et le code ont été relus ensemble. L’état observé n’a aucun projet Desktop actif, aucun `projectId`, aucun `draftId`, aucun rapport d’audit, aucun template sauvegardé et aucune opération CapCut. L’avertissement de liaison est visible; le lancement d’audit est désactivé. La capture de framebuffer n’exécute aucune action native, ne crée aucun projet, rapport, plan ou décision humaine. Le manifeste confirme le profil temporaire de diagnostic, la fixture inchangée et `actionParityTested: false`.

## Constat sur la structure actuelle

Le build affiche l’identité projet/draft dans une carte supérieure, le contrôle d’audit immédiatement dessous, puis deux colonnes pour l’éditeur de templates et l’historique. Les huit raccourcis natifs sont rendus en grille sous ces colonnes. Le panneau `Infos projet` ouvert prend en plus une partie de la largeur disponible.

La v5 assombrissait la palette et agrandissait les deux cartes, mais gardait la même organisation bandeau projet, deux colonnes, puis grille d’actions. C’était une retouche de présentation, pas la refonte structurelle demandée.

## Proposition v5.7

![Console CapCut : cible à gauche, audit central, templates à droite, actions et journal en dessous](native/capcut-audit-console.png)

La page devient une console de travail à quatre zones distinctes : cible de liaison, canvas d’audit, édition des séquences, puis raccourcis et journal. Le statut du brouillon est placé dans l’en-tête; la liaison et son action de changement sont isolées dans une colonne étroite; l’audit occupe le canvas principal. Les templates restent à portée dans un espace latéral dédié. L’historique devient un journal pleine largeur séparé des actions.

La capture représentée garde strictement l’état vide du build. Elle n’ajoute ni métrique, ni raccord, ni transition, ni suggestion, ni template enregistré. Aucun dock de contexte n’est ouvert dans cette proposition; les panneaux natifs demeurent accessibles depuis la barre du shell. Le sélecteur d’actions indique qu’un clic ouvre le formulaire natif et n’exécute rien directement.

## Correspondance des contrôles

| Contrôle ou état réel | Placement et état conservé |
|---|---|
| `projectId : aucun`, `draftId : aucune liaison` | Panneau « Cible de l’audit », valeurs exactes, aucune identité synthétique. |
| Avertissement d’égalité exacte des titres Studio/CapCut | Visible sous les deux identifiants. Il bloque l’audit jusqu’à liaison correcte. |
| `Changer de projet actif…` | Bouton actif dans la colonne gauche; route vers Projets conservée. |
| `Auditer le brouillon lié` | Action visible désactivée tant que `link_ready` est faux; aucun audit automatique. |
| Audit correspondant au projet actif | Dans le canvas central : nom, durée, cadence, pistes vidéo, raccords, références, état des miroirs et de CapCut; garde-fous, couverture, transitions, suggestions, rapport JSON et export. Aucun de ces résultats n’est dessiné pour l’état vide. |
| Inspecteur des raccords | À afficher dans le canvas après un audit valide avec raccords : navigation précédent/suivant, liste, position, transitions, mesures de piste, aperçus avant/après, remarque locale, enregistrer/copier. |
| `Templates personnalisés de transitions` | Espace droit : créer, importer/exporter JSON, liste enregistrée et actions modifier, préparer, supprimer/confirmer/annuler. La liste réelle est vide ici. |
| Éditeur de template | Nom (1–120 caractères), 1 à 24 étapes, choix de transition, retirer désactivé à une étape, ajouter actif, enregistrer actif. Valeur initiale `fondu-panneau`; aide précontrôle puis confirmation Desktop conservée. |
| Historique CapCut | Journal inférieur : recherche par action/identifiant/statut/erreur, actualiser, route `Opérations et résultats`, compte exact zéro, état vide. Avec opérations, les entrées gardent leur détail JSON, erreur, sorties et boutons de copie. |
| Huit raccourcis natifs | Les 8 commandes `available_script_ids("capcut")` restent accessibles sous forme de sélecteur : adaptateurs, inspection, précontrôle découpe, précontrôle retrait, plan transitions, appliquer, retirer toutes, restaurer. Aucun bouton ne démarre directement une écriture. |
| Shell natif et dock `Infos projet` | Le canvas occupe le workspace; ouvrir les docks reste une action du shell. Les pages métier React `/tools` sont hors périmètre. |

## États à auditer avant toute implémentation

Cette proposition ne représente que l’état initial sans liaison. Il reste à capturer dans le build natif, sans fabriquer de résultats : liaison projet valide, audit en chargement/erreur, audit chargé avec pistes et raccords, détails d’un raccord et erreur d’aperçu, template enregistré/modifié/suppression en attente, historique rempli, formulaire natif sélectionné avec son précontrôle, confirmation Desktop et reçu d’écriture/restauration. Chaque capture devra reprendre un contexte réel ou une fixture de diagnostic explicitement identifiée, et ne prouvera que ce qu’elle affiche. L’implémentation reste suspendue jusqu’à l’audit des autres interfaces et de ces états matériels.
