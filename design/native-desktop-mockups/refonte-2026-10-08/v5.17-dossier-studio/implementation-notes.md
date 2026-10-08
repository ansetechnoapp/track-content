# Dossiers et prompts — comparaison code, capture et v5.17

## Éléments vérifiés

- Exécutable `gui-diagnostics`, SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, captures 1600 × 1000. L’hôte rend le thème automatique en clair; les maquettes suivent le thème sombre des références natives fournies par l’utilisateur.
- Présentation actuelle : [`app/dossier_ui.rs`](../../../../native/track-content-desktop/src/app/dossier_ui.rs), `dossiers_module_screen` et ses gestionnaires; stockage/aperçus : [`dossiers.rs`](../../../../native/track-content-desktop/src/dossiers.rs); découverte du registre : [`project_root.rs`](../../../../native/track-content-desktop/src/project_root.rs); action du module : [`tool_catalog.rs`](../../../../native/track-content-desktop/src/tool_catalog.rs).
- Captures comparées : [aucun projet ni dossier](../observations/build-current/module-dossiers-current-v517-projectless-clean.png) et [liaison synthétique, dossier non sélectionné](../observations/build-current/module-dossiers-current-v517-active-list-clean.png). Le profil Desktop et les deux racines `project/` sont isolés sous TEMP. Le registre actif ne contient qu’un faux dossier de diagnostic; aucune source réelle n’a été lue ou copiée.
- La fixture active est `gui-fixture` / `GUI-FIXTURE-DRAFT`, avec titre synthétique identique dans le catalogue Desktop et dans CapCut. La révision reste 1. Aucune sélection de document, opération, exécution, tâche ni action métier n’est présente dans la capture active. La capture projectless a zéro projet et zéro dossier.

## Ce que montre le build courant

| État | Rendu actuel observé |
|---|---|
| Projectless | Message « Aucun projet Desktop actif. Choisis-en un dans Projets. », avertissement de liaison exacte, bouton de prévisualisation désactivé; l’import reste disponible. Le registre local est vide. |
| Projet synthétique actif | Le titre, `projectId`, `draftId` et titre CapCut sont affichés. Le dossier synthétique `00000001` apparaît dans la liste, sans sélection. Le panneau natif d’informations projet reste ouvert. |
| Mise en page | La page utilise deux grandes colonnes d’opérations en haut, puis références, recherche/tri et une liste horizontale. Avec le dock natif ouvert, la deuxième colonne déborde et coupe le bouton de prévisualisation d’import. Le chemin source réel n’est pas présent dans les nouvelles captures; le champ vide ne montre que son placeholder. |
| Ancienne image v5 | [`native/module-dossiers.png`](../native/module-dossiers.png) invente un écran de plan/prompts/notes, alors que le code consulte les fichiers canoniques `project/` et n’autorise l’édition que de `users.md`. Cette image n’est pas une référence d’implémentation. |

## Structure proposée

La v5.17 remplace les formulaires empilés par trois espaces cohérents :

1. **Bibliothèque et lecteur.** Recherche par identifiant, titre ou type; tri facultatif par type; une sélection garde le document ouvert à côté de la liste. `Info.md`, `plan.md`, `Prompts.md`, `users.md` et les fichiers autorisés de `Prompts/` restent directement accessibles. Les documents non `users.md` sont en lecture seule. `Copier le document`, le chemin de copie locale et `Enregistrer une copie` restent regroupés dans la barre du lecteur.
2. **Importer / créer.** Le bouton proposé `Importer / créer` ouvre une vue dédiée afin de donner sa largeur au formulaire. Le chemin d’import reste en lecture seule côté source; `Prévisualiser l’import` n’écrit rien. Après aperçu, l’empreinte, les comptes de projets/fichiers/artefacts/historiques, les nouveaux dossiers, les divergences et les octets restent visibles. `Confirmer l’import` ne s’active qu’après un aperçu valide du même chemin, et l’import déjà reçu reste idempotent. Le bouton de confirmation est masqué avant aperçu dans le code actuel; la désactivation visible dans la maquette est une proposition d’ergonomie.
3. **Notes protégées.** L’éditeur reste réservé à `users.md`, avec limite de 100 000 octets, `Enregistrer users.md`, `Recharger la version enregistrée` et compteur. En cas de différence SHA-256, le texte local demeure intact et la version enregistrée apparaît en lecture seule avec `Copier ma saisie locale`. La confirmation de rechargement conserve les deux choix actuels : `Abandonner ma saisie et recharger` ou `Garder ma saisie`.

La barre de références conserve les contrôles `Index des projets`, `Règles de project/` et `Mémoire opérationnelle`. L’action native affichée reste `Auditer la parité des projets entre dossiers, web et Desktop`. La carte de création ne confirme jamais une écriture immédiatement : elle montre d’abord le projet lié, le `draftId`, l’égalité exacte des titres, puis le prochain identifiant et les fichiers proposés. La confirmation écrit les documents locaux et consigne l’approbation Desktop; elle ne crée ni ne modifie Studio ou CapCut.

## États dessinés et données

- `dossiers-projectless-empty-registry.png` reprend la garde sans projet, le registre vide et l’import encore possible.
- `dossiers-library-reader-synthetic.png` est une maquette à l’état « dossier sélectionné » dérivée des chemins `open_dossier` / `load`; le build actuel n’a pas capturé cette sélection. Le faux `Info.md`, le dossier `00000001`, les identifiants et noms de prompt ne sont pas des données de production.
- `dossiers-import-create-synthetic.png` représente un projet lié avant tout aperçu. L’import n’est ni prévisualisé ni appliqué; le prochain dossier n’est ni prévisualisé ni créé. Les champs de résultat restent absents jusqu’au retour réel des handlers.
- `dossiers-users-notes-conflict.png` illustre le conflit SHA avec deux contenus entièrement fictifs. Ce n’est pas un conflit réellement créé dans le registre.

Les révisions divergentes restent des panneaux de comparaison en lecture seule, séparés de la version active, avec copie/export de la version importée. Les maquettes n’inventent aucune empreinte ni révision divergente. Les erreurs d’aperçu, le chemin modifié, l’import déjà appliqué, la progression/annulation, l’Index modifié entre aperçu et écriture, la collision de dossier et le résultat de création restent à capturer avant implémentation.

## Mouvement natif proposé

- Le passage Bibliothèque ↔ Import/Création utilise une transition sobre de 140–160 ms; réduire à une permutation sans fondu si le système réduit le mouvement.
- La sélection d’un dossier garde la liste et le scroll stables; le lecteur change avec un fondu bref (100–120 ms). Aucun déplacement de cartes ou de dossiers n’est animé.
- L’import asynchrone garde la ligne d’état et l’indicateur de progression visibles en place. Le statut vient des phases et compteurs réels; pas de jauge prévisionnelle inventée.
- Le conflit `users.md` apparaît près de l’éditeur, sans secousse ni remplacement du brouillon. Les reçus de sauvegarde utilisent seulement le résultat réel du stockage.

Ces timings décrivent une intention; aucun mouvement n’a été implémenté ou mesuré. Aucune page métier React `/tools` n’a été modifiée. Les composants natifs Rust/egui n’ont pas été modifiés par cette tranche; le travail reste au stade de maquettes et d’audit.
