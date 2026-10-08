# Notes d’implémentation — Paramètres v5.22

## Propriétaires

- `app/workspace_screens_ui.rs::settings_screen` : thème, densité, préférences de disposition, projet actif, chemin local, version et retours d’opération.
- `app/shell_ui.rs` et `layout.rs` : rail, onglets, tiroir de modules, inspecteur, panneau droit et position/visibilité du Terminal.
- `app/app_state.rs` : valeurs initiales et chargement des préférences du profil.

## État capturé

Capture fraîche du binaire `gui-diagnostics` SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021`, 1600 × 1000. Le profil, le dossier Desktop et la racine projet vide sont sous `%TEMP%`. La page montre `Auto` avec Windows clair, `Standard`, bibliothèque fermée, contexte inspecteur fermé, panneau droit visible, Terminal fermé, position `En bas`, aucun projet actif, chemin local synthétique, version `0.1.0` et aucun message de retour. Les interactions du diagnostic sont neutralisées.

## Correspondance code–capture–maquette

| Contrôle | Capture/build actuel | Proposition |
|---|---|---|
| Thème et densité | Clair, Sombre, Automatique; détection du thème Windows lorsque Auto; Standard et Compact. | Mêmes libellés, même sélection et même état détecté. |
| Disposition | `Bibliothèque de modules ouverte`, `Contexte inspecteur à droite`, `Panneau latéral droit visible`, `Panneau Terminal visible`; `En bas` ou `À droite`; `Réinitialiser la disposition`. | Les quatre états capturés sont respectés; le bouton et les deux positions restent distincts. La maquette n’ajoute pas `Terminal à gauche`. |
| Projet | Message projectless; lorsque des IDs sont présents, le code rend les commandes Copier pour `projectId` et `draftId`. | L’état vide correspondant est montré sans identifiant fictif. Les commandes copiables ne sont pas affichées sans ID. |
| Profil local | `Dossier des données locales`, chemin résolu par `local_root_os`, puis `Copier le chemin` et `Ouvrir le dossier`; une erreur de résolution rend un message d’erreur. | Le chemin du profil temporaire est signalé comme synthétique; les deux actions présentes sont conservées. L’état d’erreur n’est pas représenté dans cette image. |
| Informations | Version issue de `CARGO_PKG_VERSION`; note de conservation des projets et artefacts après désinstallation. | Texte et version exacts de la capture. Les retours `settings_feedback` et `layout_feedback` restent absents, comme dans l’état capturé. |
| Coque | Rail destinations, menu, onglets, modes natif/web et commandes dock visibles. Le panneau de modules est fermé. | Même état de coque avec le tiroir modules replié; le [rendu séparé ouvert](../v5-focus-workspace/native/module-library-open.png) documente son alternative. |

L’ancienne maquette [v5 Paramètres](../v5-focus-workspace/native/settings-default.png) omettait les cases de disposition et le contexte des IDs, et dessinait une option `Terminal à gauche` non présente dans le code. Elle est conservée comme archive, pas comme référence d’implémentation. La maquette v5.22 corrige ces écarts.

## Proposition de structure

Garder chaque contrôle dans `settings_screen` et déplacer son rendu en deux zones, sans modifier son callback ni son propriétaire. Réutiliser `save_ui_appearance`, `save_ui_density`, `reset_layout_preferences`, `mark_layout_preferences_dirty` et les commandes de copie/ouverture existantes. Les erreurs de sauvegarde/résolution gardent leurs couleurs et leur texte actuels. Le réarrangement n’introduit aucune nouvelle préférence ni écriture.

## Mouvement

Transition d’onglet ou d’ouverture du tiroir : fondu bref de 100–140 ms; état final immédiat pour la lisibilité. Les changements de thème appliquent directement les styles déjà utilisés. Aucun contrôle, animation ou préférence de mouvement réduite n’est ajouté.
