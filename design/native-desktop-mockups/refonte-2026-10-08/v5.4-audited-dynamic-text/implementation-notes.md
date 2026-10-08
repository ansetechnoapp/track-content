# Texte dynamique — audit et proposition v5.4

## Preuves examinées

- Capture du build actuel : [module-dynamic-text-current-v53.png](../observations/build-current/module-dynamic-text-current-v53.png), 1600 × 1000, exécutable `gui-diagnostics`, SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`. Manifeste : [module-dynamic-text-current-v53-manifest.json](../observations/build-current/module-dynamic-text-current-v53-manifest.json).
- Propriétaire natif : `native/track-content-desktop/src/app/dynamic_text_ui.rs::dynamic_text_module_screen`.
- Defaults et modèle : `native/track-content-desktop/src/dynamic_text.rs::Draft::default`, `Template`, `create_cues` et `Draft::preflight`.
- Actions allowlistées : `native/track-content-desktop/src/tool_catalog.rs`, modules `dynamic-text` et précontrôle/rendu associés.
- Ancienne proposition : `v5-focus-workspace/native/module-dynamic-text.png`.

La capture actuelle est en thème Auto clair. Le profil est isolé et le projet actif est vide; aucun brouillon CapCut, média, résultat, demande, précontrôle moteur ou rendu n’est présent. L’image prouve le rendu de cet état; le manifeste confirme `actionParityTested: false`.

## État réel vérifié dans le code

Le draft sans réglage enregistré sélectionne `Sous-titre propre`, décrit par `Lecture stable, contraste élevé et mouvement discret.`. Il contient le titre `Sous-titre propre`, le texte `Voici une idée claire à retenir` (31 caractères), une durée de 30 secondes, la case `Afficher la barre de progression` cochée et l’accent `#c9f467`. Le modèle utilise la zone sûre `lower`, un maximum de 2 lignes et reste éditable dans CapCut.

La qualité est `Aperçu · 540 × 960`; l’autre choix réel est `Rendu final · 1080 × 1920`. Le format est `30 fps · 9:16`. Le précontrôle de draft est prêt même sans projet : 6 mots, environ 1 ligne et 30 secondes. L’aperçu natif montre le titre, le premier cue `Voici`, la progression à 0,35 et précise qu’il s’agit d’un aperçu statique avant un rendu MP4 confirmé.

`Copier le SRT` et `Copier le manifeste JSON` sont utilisables dans l’état vide. `Enregistrer SRT + manifeste dans les résultats` demande un projectId; `Créer la demande et préparer le précontrôle du MP4` demande aussi un projet et aucune exécution de rendu active. Ces deux commandes sont donc désactivées dans la capture. Le panneau `Rendu MP4` indique que la demande vient du draft courant et du projectId natif. Le rendu final demande la confirmation Desktop et le bail `heavy-render`; les seuils de disque et ressources sont des estimations, aucun pic matériel n’est mesuré.

## Écart de la proposition v5 précédente

`module-dynamic-text.png` reprenait les deux colonnes du code actuel. Elle omettait la sélection de qualité, la durée réglable, la case de progression et plusieurs contrôles exacts. Elle affichait en plus `1080 × 1920` dans l’aperçu alors que le défaut réel est `540 × 960`. Cette version n’était donc pas assez distincte ni assez fidèle.

## Proposition v5.4

![Éditeur, scène et inspecteur pour Texte dynamique](native/dynamic-text-editorial-studio.png)

La structure devient un éditeur à trois zones :

1. **Édition à gauche** : qualité MP4, template, titre, texte et nombre de caractères, puis durée, progression, accent et zone sûre.
2. **Scène au centre** : un aperçu vertical 9:16 nettement dominant avec le titre, le premier cue et la barre de progression. La note rappelle que l’aperçu est statique et que le MP4 n’existe qu’après confirmation du rendu.
3. **Inspection à droite** : précontrôle, accordéon de cues replié comme dans l’état initial, exports et garde du rendu MP4.

Ce déplacement change la lecture de page : les réglages ne partagent plus le même rang visuel que l’aperçu et les sorties ne sont plus reléguées sous les colonnes. Le rail réduit de v5 laisse l’espace principal au travail; le panneau de contexte reste ouvrable depuis le shell. Les onglets de l’application et le shell natif, y compris « Outils web » et ses docks, restent disponibles.

## Correspondance contrôle par contrôle

| Élément de la proposition | Source et comportement conservé |
|---|---|
| `Contexte du projet`; `projectId : aucun`; `draftId CapCut : aucune liaison`; `Changer le projet actif…` | Valeurs réelles du profil vide; le bouton navigue vers l’écran Projets. |
| `Qualité du MP4` avec `Aperçu · 540 × 960` | Valeur par défaut; le menu conserve aussi `Rendu final · 1080 × 1920`. |
| `Template` et description | Valeurs exactes de `TEMPLATES[0]`; les autres templates restent dans le menu. |
| `Titre du résultat` / `Texte à animer` | Draft par défaut. Le champ garde la limite de 5 000 caractères et jusqu’à 400 cues; compteur exact : 31 / 5 000. |
| `Durée (secondes)` · 30 s, plage 3–180 | Valeurs du slider natif et constantes `MIN_DURATION_SECONDS` / `MAX_DURATION_SECONDS`. |
| `Afficher la barre de progression` cochée | Valeur `show_progress` par défaut. |
| `Couleur accent` `#c9f467`; `Zone sûre : lower`; `Maximum 2 ligne(s)` | Accent et contraintes du template sélectionné. |
| Aperçu natif · 9:16, titre et `Voici` | Aperçu statique construit depuis le draft; le premier cue est affiché, pas une vidéo inventée. La qualité sélectionnée reste visible à gauche. |
| `Précontrôle prêt`; 6 mots, environ 1 ligne, 30 secondes | Résultat de `Draft::preflight`; il ne dépend pas d’un projet. Le texte de domaine reste exact. |
| `Cues synchronisés · 6 mot(s)` fermé | État initial de `ui.collapsing`; ouverture réelle fournit début, durée, rôle et texte pour chaque cue. |
| `Copier le SRT`, `Copier le manifeste JSON` | Actions de presse-papier disponibles sans projet. |
| `Enregistrer SRT + manifeste dans les résultats` grisé | Activé seulement si le précontrôle est prêt et le projectId non vide. |
| `Créer la demande et préparer le précontrôle du MP4` grisé | Activé seulement si le précontrôle est prêt, un projet existe et aucun rendu n’est actif. |
| `Rendu MP4` et confirmation Desktop / bail heavy-render | Texte du panneau actuel; aucun reçu, chemin ou statut moteur n’est simulé. |

Le bas du formulaire `render_module_action_form(ui, "dynamic-text")`, les erreurs/notices, les résultats enregistrés, l’aperçu d’artefact, le reçu de précontrôle, les confirmations de commande et les détails d’exécution restent conditionnels ou plus bas que la capture du build. Ils ne sont pas remplis artificiellement dans cette maquette.

## États à capturer avant une implémentation native

Cette maquette couvre uniquement le défaut sans projet. Il reste à comparer les variantes avec projet valide, qualité finale, texte modifié, précontrôle bloquant, export sauvegardé et artefacts, aperçu d’artefact, demande versionnée créée, succès/échec du précontrôle moteur, plan allowlisté, confirmation Desktop, rendu en attente/en cours/terminé/échoué et historique d’opération. Aucun clic ni effet de commande n’est prouvé par l’image du build.

La page métier React `/tools` est exclue de la refonte. Seuls le shell natif, sa WebView2 et ses docks restent dans le périmètre.
