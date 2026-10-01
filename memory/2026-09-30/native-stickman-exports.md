# Exports stickman immuables dans Track Content Desktop — 30 septembre 2026

## Contexte

Poursuite de la migration des deux pages stickman de `/tools` vers l’application Rust/egui, le 30 septembre 2026. Le parcours natif rendait déjà les neuf images, leurs prompts, le prompt maître, les trois presets et les exports disponibles depuis la GUI et la CLI.

## Symptôme observé

Les exports individuels utilisaient des chemins fixes dans `%LOCALAPPDATA%\TrackContent\Desktop\resources`. Une nouvelle exportation écrivait directement ces chemins et pouvait remplacer un fichier antérieur portant le même nom. Le bundle réutilisait lui aussi un répertoire fixe.

## Cause confirmée

`export_video`, `export_manifest`, `export_pose` et `export_bundle` appelaient `fs::write` sans vérifier le contenu existant. Aucun suffixe de version ni empreinte ne protégeait les ressources précédemment exportées.

## Résolution

- Centralisé l’écriture des ressources dans une fonction exclusive `create_new` avec vérification des octets.
- Un fichier déjà identique est réutilisé. Si le nom demandé contient un autre contenu, la nouvelle copie reçoit un suffixe SHA-256; le fichier existant reste intact.
- Les bundles sont écrits dans un dossier dont le nom contient l’empreinte de l’ensemble des ressources; une seconde exportation identique réutilise les mêmes chemins.
- Mis à jour le README natif et la matrice de parité; le statut stickman reste partiel, car le lecteur vidéo natif et le rendu d’une scène selon le preset ne sont pas raccordés.

## Prévention

Tout export depuis l’application Desktop doit vérifier les collisions avant l’écriture, réutiliser seulement un fichier dont l’empreinte correspond, et garder les contenus divergents sous un chemin distinct.

## Validation

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 36/36 tests réussis.
- Le nouveau test crée un fichier utilisateur sous le nom MP4 attendu, vérifie que son contenu reste inchangé, puis confirme que l’export versionné est réutilisé à l’identique.
- Le test du bundle confirme les 11 sorties et l’idempotence des chemins.

## Limites / risques

La validation couvre la logique d’écriture et les octets des ressources; elle ne valide pas la lecture vidéo intégrée, le rendu d’une scène personnalisée ni l’installateur Windows. La suite Rust affiche un avertissement préexistant pour `local_desktop_artifact_path` inutilisée dans `app.rs`.

## Mise à jour — lecture assistée depuis les pages stickman

Après export du MP4, les deux pages stickman proposent maintenant « Lire le MP4 » via l’application Windows associée ainsi que la copie du chemin et l’ouverture du dossier de ressources. Cela évite de rechercher le fichier manuellement; la vidéo n’est pas lue dans la fenêtre egui. La fonction de validation de chemin précédemment inutilisée est maintenant appelée par le centre des artefacts.

Validation après le raccordement : `cargo test --manifest-path native/track-content-desktop/Cargo.toml --quiet` passe 37/37. Aucun lecteur embarqué ni renderer de scène personnalisé n’a été ajouté; le paquet installable reste absent.
