# Commandes CLI dans le Terminal intégré

## Contexte

Le 4 novembre 2026, l’utilisateur a fourni une capture de Windows Terminal affichant la bannière et les métadonnées de `ffplay` pour un fichier `preview.mp4` sous le dossier Desktop `editing-studio`. Il a demandé que les commandes de ce type soient gérées dans les Terminaux intégrés lorsque le logiciel est ouvert.

La session Desktop vivante a été observée avec `agent-control.mjs status`. Elle utilise `target/debug/track-content-desktop.exe`, le projet `projet-777d310e-93ff-4e7c-b546-838c5ce79553` et la composition `291fb57d-c21c-4a9b-ae44-f6f64382107d`. Une capture native egui a été prise dans le même état : `C:\Users\kevin\.track-content\TrackContent\Desktop\agent-snapshots\fa2c5c687ddbbdf55e99990231dcac302a5aa7bcb1241b21ab0db7239cb59392.png`.

## Symptôme observé

La capture utilisateur montre une fenêtre Windows Terminal distincte avec la sortie de `ffplay`. La capture native courante montre le Studio de montage et son lecteur vidéo intégré. Le parent actuel de Windows Terminal est `sihost.exe`, pas le processus Desktop; aucun processus `ffplay` courant n’a été observé parmi les enfants de Desktop.

## Cause confirmée

Le dépôt courant ne contient pas de référence ni de lanceur `ffplay`. L’exécutable Desktop actif est le build `target/debug/track-content-desktop.exe`, daté du 4 novembre; il ne contient pas de chaîne `ffplay`. Le lecteur natif du Studio utilise WebView2; l’aperçu d’artefact appelle FFmpeg depuis `app/artifact_preview_ui.rs` et consomme `stdout` comme des frames RGBA, avec les erreurs lues séparément depuis `stderr`. Ce flux ne peut pas être branché directement sur un terminal sans détruire les frames.

Les services applicatifs qui ont besoin d’une console visible utilisent déjà le Terminal PTY : le serveur de prévisualisation HyperFrames et le serveur `/tools` passent par `ManagedProcessSpec` et `Workspace::start_managed_process_tab`. FFprobe, FFmpeg, la capture micro et le rendu Node non interactifs gardent des sorties cachées ou leurs protocoles de données; le rendu reçoit notamment un flux JSON. Les sessions de processus gérés désactivent actuellement la saisie clavier directe; une action applicative qui lance un outil contrôlé par touches, comme `ffplay`, doit ajouter le transfert de ces touches au PTY ou utiliser une session shell intégrée.

## Résolution et prévention

La règle permanente est inscrite dans `memory/agents/07-logiciel-de-bureau.md` : avec une session Desktop vérifiée, lancer dans le Terminal intégré les commandes visibles/interactives de l’agent et relier les actions de l’application qui démarrent ce type de processus à son PTY géré. Pour l’action montrée, aucun lanceur applicatif `ffplay` n’existe à migrer; les autres services applicatifs avec une console visible utilisent déjà le PTY. Garder les flux binaires de décodage sur leurs pipes de données et n’envoyer au Terminal que les diagnostics textuels.

## Validation

`agent-control.mjs status` a confirmé la session Desktop et son projet; `agent-control.mjs snapshot` a produit une capture native egui, puis un second état a montré que la fenêtre était réduite à 160 × 28 points sur Navigateur; aucune interaction de lecture n’a été injectée dans cet état. L’audit des lanceurs Rust et scripts confirme l’absence de lanceur `ffplay`, la lecture WebView2 du Studio et les deux services applicatifs reliés au PTY. Le binaire debug actif est postérieur aux sources examinées et ne contient pas la chaîne `ffplay`. L’arbre courant n’a montré aucun processus `ffplay`; Windows Terminal n’était pas un enfant direct de Desktop, ce qui ne suffit pas à attribuer son lancement. Aucun code Rust n’a été modifié parce qu’aucun callsite applicatif `ffplay` n’existe dans l’arbre courant. Aucun test ni commande `ffplay` n’a été exécuté.

## Limites / risques

La capture prouve que `ffplay` s’affichait dans un terminal séparé, mais ne contient ni ligne de commande ni identité du processus parent. L’origine exacte est inconnue; l’absence d’un callsite dans le code courant établit seulement que ce Desktop ne lance pas directement `ffplay` depuis le lecteur actuel. Le code du lecteur vidéo reste intégré et la règle s’applique aux futurs callsites applicatifs de commandes visibles.
