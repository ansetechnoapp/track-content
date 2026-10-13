# HyperFrames Studio — section locale intégrée

## État

Proposition pré-code pour une seule destination native, demandée le 12 octobre 2026. Les images montrent l’interface locale HyperFrames Studio dans le shell Desktop; elles ne prouvent pas encore que WebView2 affiche la page.

## Éléments observés

- La capture native [Studio de montage 1280 × 820](../studio-de-montage-2026-10-11/post-build-captures-2026-10-12/studio-review-1280x820-final-r5/editing-studio.png) provient du build gui-diagnostics et concorde avec le shell actuel : menus, onglets, choix Atelier natif / Outils web / Studio de montage et panneau commun. Le code courant porte ces écrans dans Screen, shell_ui.rs et editing_studio_ui.rs. Aucune destination HyperFrames Studio n’existe encore.
- La page locale observée dans le navigateur a le titre HyperFrames Studio et répond en HTTP 200 sur http://localhost:3002/. Le processus identifié est hyperframes preview --port 3002 --foreground --no-open --force-new; son paquet local est HyperFrames 0.8.149.
- La capture live n’est pas conservée dans le dépôt parce qu’elle montre une composition du projet de production. Le DOM observé confirme les commandes Capture, Inspector, Window, Export, Compositions, Assets, Code, Catalog, Preview, Design, Layers, Renders, Variables et Timeline.
- L’AX et la capture de la page montrent aussi le menu de fenêtre, le changement de thème, le lecteur, les outils de timeline et les commandes de composition. Le Studio de montage natif reste une autre destination.

## Proposition

La nouvelle destination HyperFrames Studio apparaît à côté de Studio de montage dans la navigation principale et ouvre la page locale dans une WebView2 embarquée. Une barre native compacte montre l’adresse, l’état de connexion et Actualiser. La surface réutilise le shell natif et garde le contenu éditorial de HyperFrames dans sa propre application web.

Les deux images sont des rendus déterministes à 1280 × 820. Le shell natif est repris de la capture du build; le contenu web intérieur est un schéma synthétique de l’interface observée, pas une capture de la page utilisateur. La WebView embarquée affichera le site réel; la variante hors ligne montre l’état de connexion et l’action Réessayer sans démarrer ni arrêter le processus HyperFrames.

- [Section ouverte — service disponible](hyperframes-studio-online.png)
- [Section ouverte — service indisponible](hyperframes-studio-offline.png)
- [Correspondance des contrôles et spécification](implementation-spec.md)
- [Script de rendu déterministe](render_mockup.py)

## Correspondance des commandes

| Contrôle proposé | Action |
|---|---|
| HyperFrames Studio dans la navigation | Ouvre ou sélectionne l’onglet de la destination dédiée. |
| Adresse locale affichée | Montre http://localhost:3002/; aucune saisie d’adresse n’est ajoutée. |
| Actualiser / Réessayer | Recharge la vue intégrée ou relance la vérification si le service est hors ligne. |
| Contrôles du site | Restent ceux du Studio web actuellement servi sur le port 3002. |

Le profil WebView2 est propre à HyperFrames Studio. La navigation intégrée reste limitée à l’origine locale du Studio, avec l’alias loopback 127.0.0.1 sur le même port pour les ressources qui le requièrent. Les onglets Web Tools et Sites gardent leurs profils et leurs parcours séparés.

Les exports déclenchés par l’utilisateur sont enregistrés dans `TrackContent/Desktop/hyperframes-studio-downloads`. Le navigateur accepte les formats usuels de rendu et de sous-titres, et refuse les téléchargements provenant d’une autre origine que le serveur local, hormis les exports Blob/Data créés par la page.

## Build et revue visuelle — 12 octobre 2026

Le build `cargo build --offline --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit. Une capture native à 1280 × 820, générée sur un profil temporaire, confirme la nouvelle destination sélectionnée, l’adresse et l’état **Connecté** lorsque le serveur répond. Le dossier WebView2 et son `DevToolsActivePort` sont créés pour le profil dédié. Le captureur egui n’inclut pas les pixels du HWND enfant WebView2; la capture montre donc le shell natif, pas le contenu rendu de la page. L’inspection directe des pixels embarqués reste à qualifier dans une fenêtre interactive.

- [Capture du build — en-tête natif 1280 × 820](post-build-native-header-1280x820.png)
