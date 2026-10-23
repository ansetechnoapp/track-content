# Spécification d’implémentation — Convertir les légendes CapCut

## Disposition appliquée

La page native `reuse` se réorganise selon la largeur de contenu mesurée par l’écran. Le dock garde son rendu et sa commande de visibilité existants. Le titre, le résumé et le comportement métier des commandes restent inchangés.

### Dock droit masqué — espace principal large

- Viewport capturé : 1280 × 820; rail natif : 75 px.
- Trois cartes sur une ligne : **Contexte d’exécution** (282 px), **Actions natives déjà raccordées** (420 px), puis **Résultat natif · précontrôle et conversion** dans l’espace restant; espacement de 14 px.
- La mise en page d’action existante présente ses boutons verticalement dans cette carte large.
- Au pied de page, le volet **Réglages, actions et limites recensés** reste replié à gauche; **Copier l’identifiant du module** est aligné à droite sur la même ligne.

### Dock droit affiché — espace principal étroit

- Même viewport et même rail; la colonne centrale est rétrécie par le dock existant.
- Les trois cartes pleine largeur s’empilent dans l’ordre **Contexte d’exécution**, **Actions natives déjà raccordées**, puis **Résultat natif · précontrôle et conversion**.
- Les deux boutons d’action sont côte à côte lorsque la largeur intérieure le permet; sinon ils sont empilés.
- Au pied de page, l’inventaire replié occupe la première ligne et le bouton de copie passe sur la ligne suivante, aligné à droite. Ce placement évite leur chevauchement dans la zone étroite.

Le dock affiché et masqué utilise le même écran, le même projet et les mêmes commandes. Seule la géométrie disponible modifie l’organisation des cartes et du pied de page.

## Changements exacts dans la source

| Fichier | Changement |
|---|---|
| `native/track-content-desktop/src/app/module_router.rs` | Ajout d’un rendu dédié à `reuse`, avec trois cartes sur la même rangée quand `content_width >= 900`, empilement sous ce seuil, cartes d’actions dimensionnées selon l’espace, et pied de page adapté à sa largeur. |
| `native/track-content-desktop/src/app/script_ui.rs` | Le rendu commun des raccourcis d’action peut être placé dans la carte parente sans bordure imbriquée; les autres modules gardent leur encadrement d’origine. Les callbacks et effets des commandes sont conservés. |

Aucun identifiant, texte métier, garde de confirmation, action, résultat ou état n’a été ajouté ou remplacé. Le précontrôle reste en lecture seule; l’écriture de conversion demeure soumise à la confirmation Desktop existante.

## Textes et contrôles conservés

| Élément | Texte / valeur | Origine |
|---|---|---|
| Titre | `Convertir les légendes CapCut` | `module.title` |
| Catégorie | `CapCut · reuse` | `module.category` et `module.id` |
| Résumé | `Convertir les légendes Pro en textes standards sur une nouvelle piste idempotente.` | `module.summary` |
| Contexte | `Contexte d’exécution` | `module_router.rs` |
| Projet | `projectId : projet-3f424433-6d23-4ac7-8b78-56d34be295d7` | état live du shell |
| Brouillon | `draftId : 94D1C057-99FA-46BF-B50-E5D052FBC705` | état live du shell |
| Métadonnée | `Projet : Une minute pour commencer · révision 1 · source d1` | registre actif |
| Contrôle projet | `Changer le projet actif…` | ouvre **Projets** |
| Actions | `Actions natives déjà raccordées` | raccourcis natifs |
| Description | `Les formulaires utilisent les entrées et précontrôles du registre partagé; les écritures et rendus nécessitent une confirmation Desktop.` | inventaire courant |
| Précontrôle | `capcut.caption-conversion-preflight` | lecture seule |
| Conversion | `capcut.caption-conversion-apply` | écriture soumise à confirmation Desktop |
| Raccordement | `Les commandes allowlistées apparaissent ici après sélection. Les modules sans commande enregistrée restent signalés comme non raccordés.` | statut courant |
| Résultat | `Résultat natif · précontrôle et conversion` | panneau de résultat |
| Résultat vide | `Lance d’abord le précontrôle ou la conversion depuis les commandes ci-dessus. Le run sélectionné restera consultable ici après son retour.` | aucun run sélectionné |
| Inventaire replié | `Réglages, actions et limites recensés` | volet repliable |
| Copie | `Copier l’identifiant du module` | copie `reuse` |

## État et preuve live

- Même état de projet/draft avant et après : **Une minute pour commencer**, `projectId` `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`, `draftId` `94D1C057-99FA-46BF-B50-E5D052FBC705`.
- Aucun formulaire d’action sélectionné, aucun run chargé et résultat vide.
- Dock masqué dans la première paire de captures; dock affiché dans la seconde.
- Les quatre images sont des snapshots live du framebuffer natif à 1280 × 820. Les images après proviennent du bundle recompilé `1c8f605c4260bd9cf546c738706249de2a5c0b7d487c3f15b02c9489db3dd2a2`; SHA-256 de l’exécutable : `9e8461e4f947ff57286927ba7d0f817fbb2c57f85dd4c3e165db245820434859`.
- La capture ne contient pas les pixels du document CEF dans la fenêtre enfant. Le statut de l’agent signalait **Le pont des scripts agents ne répond plus**; aucun bouton métier n’a été activé et l’exécution des commandes n’est pas validée par cette preuve.

Voir le [README avec les quatre captures côte à côte](README.md) pour comparer les états.
