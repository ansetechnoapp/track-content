# Pipeline audio Audacity — audit et proposition v5.6

## Sources examinées

- Capture actuelle : [module-audio-current-v56.png](../observations/build-current/module-audio-current-v56.png), 1600 × 1000, build natif `gui-diagnostics`, exécutable SHA-256 `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd`. [Manifeste](../observations/build-current/module-audio-current-v56-manifest.json).
- Écran : `native/track-content-desktop/src/app/audacity_ui.rs::audacity_module_screen`.
- État, liaison et gardes : `native/track-content-desktop/src/app/app_state.rs`, `audacity_ui.rs` et `tool_catalog.rs`.
- Maquette de comparaison : `v5-focus-workspace/native/module-audio.png`.

La source et la maquette de comparaison ont été vues côte à côte. Le binaire actuel est plus récent que le propriétaire Rust; la capture est bien de ce build. Le profil diagnostique n’a pas de projet Desktop sélectionné, de fichier Audacity, de liaison enregistrée, de statut de surveillance chargé, de run sélectionné ni de variante prête. Aucun plan ou décision humaine n’a été créé; aucune action n’a été exécutée. La capture est claire sous le thème Auto, tandis que cette proposition explore le thème sombre déjà présenté dans les autres maquettes natives.

## Code et capture actuels

Le titre est `Audio · Audacity`; son sous-titre décrit la prise Audacity vers une piste CapCut et rappelle que l’état et les identifiants sont repris. Le texte secondaire indique que les commandes sont allowlistées et que chaque écriture conserve son précontrôle et l’approbation Desktop. `Projet Desktop actif` montre l’avertissement `Sélectionne un projet Desktop avant de lier Audacity.` et le bouton `Choisir le projet Desktop…`.

À l’étape 1, aucun chemin `.aup3` n’est sélectionné. `Choisir un fichier .aup3…`, `Contrôler Audacity` et `Relire la liaison` sont actifs. L’adaptateur sélectionné est `3.7.x` (le choix `4.x` existe aussi). L’aide exacte dit : `Choisis le .aup3 exact à surveiller. Le fichier ne sera ni déplacé ni renommé.` `Lire les pistes et l’empreinte` et `Précontrôler le lien` sont désactivés, car le fichier et le titre exact du projet ne sont pas encore établis. Aucun résultat de pistes ou d’empreinte n’est visible.

À l’étape 2, `Actualiser l’état et les prises` est actif, `Démarrer la surveillance…` désactivé et `Arrêter la surveillance…` actif. Aucun statut n’a encore été demandé : le code ne rend ni état watcher, ni liste de runs, ni sortie de run avant le chargement. La maquette garde donc cette zone sans prises inventées.

À l’étape 3, la liste de variantes prêtes est vide et l’avertissement `Aucune variante n’est encore prête pour cette prise.` apparaît. L’approbation audio est décochée; la transcription est incomplète et sa case d’approbation est désactivée. `Enregistrer ces décisions…` est désactivé faute de run sélectionné, variante prête et approbation. Le rappel sur l’approbation de transcription et la confirmation Desktop est conservé.

À l’étape 4, `Préflight bloqué tant que le projet actif n’a pas de draftId CapCut lié et un titre strictement identique.` est visible; les deux actions CapCut sont désactivées. `Toutes les actions allowlistées · 13` est replié. L’inspecteur de module et l’état de portage visibles dans le panneau droit courant ne sont pas reproduits dans le canvas : ils restent accessibles via `Infos projet` dans le shell natif.

## Pourquoi la galerie v5 doit être reprise

La v5 introduisait le rail d’icônes et une apparence sombre, mais gardait quatre cartes d’étapes en grille 2×2, avec le contexte projet en bandeau au-dessus et la zone CapCut en bas d’une colonne. La capture actuelle conserve déjà presque cette même organisation : deux colonnes d’étapes, avec CapCut pleine largeur. Les palettes et la symétrie améliorent la finition sans changer assez la lecture du travail. Ce n’est pas une base suffisante pour la refonte demandée.

## Proposition v5.6

![Trois espaces de travail et une zone d’écriture CapCut séparée](native/audacity-signal-workbench.png)

La hiérarchie devient trois zones fonctionnelles alignées : source Audacity, surveillance des prises, écoute/décisions. La sélection de projet devient le contexte supérieur commun. L’écriture CapCut s’étend ensuite sur toute la largeur comme une étape de sortie avec ses gardes visibles. Cela retire la symétrie de grille précédente et distingue la préparation, le suivi et la décision d’écoute.

La proposition réorganise les éléments présents sans introduire une waveform, une prise, une variante, un état de watcher ou une confirmation fictive. Elle ne promet aucune animation. Le spinner et le rafraîchissement automatique existants continuent d’indiquer l’activité lorsque l’état de surveillance est réellement chargé.

## Correspondance contrôle par contrôle

| Élément | Comportement et valeur conservés |
|---|---|
| Contexte `Projet Desktop actif`; avertissement et `Choisir le projet Desktop…` | Aucun projet actif; le bouton navigue vers Projets. |
| `Choisir un fichier .aup3…`, `Contrôler Audacity`, `Relire la liaison` | Commandes visibles et actives dans l’état sans projet/fichier. |
| `Version de l’adaptateur` · `3.7.x` | Menu natif avec `3.7.x` et `4.x`. |
| Aide `.aup3` et actions de piste/précontrôle | `Lire les pistes et l’empreinte`, `Précontrôler le lien` restent désactivés sans fichier valide et sans correspondance exacte du titre. |
| Surveillance | Actualisation active; démarrer désactivé sans liaison; arrêter actif selon le code actuel. Aucun watcher/run n’est affiché avant le retour du statut. |
| Variante et décisions | Liste des variantes prêtes vide; avertissement réel; audio non approuvé; transcription incomplète/non approuvable; sauvegarde des décisions désactivée. |
| Ajout CapCut | Avertissement exact de liaison et titre; précontrôle et ajout désactivés. L’action finale n’est autorisée qu’avec draftId lié, titre CapCut exact, run et approbation audio correspondante, puis précontrôle courant. |
| `Toutes les actions allowlistées · 13` | Accordéon replié, conservé comme accès aux commandes déclarées. |
| `Infos projet`, panneau bas, Terminal, WebView | États de shell natif; ils restent accessibles par les commandes du shell et ne sont pas des pages React `/tools`. |

## États utiles restant à capturer

Avant implémentation, comparer les variantes avec projet actif et titre CapCut exact, sélection d’un fichier `.aup3` valide/invalide, retour santé Audacity, empreinte/pistes, liaison existante et remplacement, état du watcher, prises terminées/échouées, sorties de run, variante prête, écoute séquentielle/A-B, transcription complète, approbations, précontrôle CapCut, confirmation Desktop, ajout/rollback et erreurs. Le manifeste courant indique `actionParityTested: false`; la capture présente prouve uniquement le rendu initial.

Les pages métier React `/tools` sont explicitement exclues de la refonte. Le shell Desktop Outils web, la WebView2 et ses docks restent dans le périmètre natif.
