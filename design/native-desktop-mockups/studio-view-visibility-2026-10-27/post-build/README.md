# Preuves post-build — visibilité des vues du Studio

## Build

- Bundle : `c833c5f6f47dd09f351b01fa4331953eaf6cc316dc137815cd4635fa4e46b4a6`
- Exécutable : `native/track-content-desktop/target/agent-updates/c833c5f6f47dd09f351b01fa4331953eaf6cc316dc137815cd4635fa4e46b4a6/track-content-desktop.exe`
- SHA-256 de l’exécutable : `56c920fe3c178bd0f97ccc1c125770f6c47bd06d958cac738ef258fb7edab133`
- Projet affiché : **Expérience avec une bouteille Mirinda**
- Capture : 1920 × 1032, fenêtre Desktop maximisée, panneau Navigateur masqué pour reprendre la largeur de l’image utilisateur.

## Captures

| Fichier | État montré | SHA-256 |
|---|---|---|
| [`manager-auto-1920x1032.png`](manager-auto-1920x1032.png) | Menu ouvert après réinitialisation; **Montage vidéo** et **Timeline** cochés avec contenu, **Frame sélectionnée** et **Lecteur vidéo** masqués automatiquement | `8c4db1d4edbc7187ffac120815a3573f114730870b77e8e151a75626f5960151` |
| [`frame-manually-enabled-1920x1032.png`](frame-manually-enabled-1920x1032.png) | **Frame sélectionnée** réactivée manuellement; l’onglet apparaît malgré l’absence de frame | `f1c0bf58e6b761fdb82cd06e03bcb78473aba3a9f377b4cde90aea4c30a7d048` |

Le bouton **Rétablir les règles automatiques** a ensuite supprimé ce choix manuel; **Frame sélectionnée** est redevenue masquée. La fenêtre finale est restée ouverte sur **Montage vidéo** avec l’état automatique. La revue visuelle indépendante a confirmé la lisibilité des cases, des libellés et des états.

Les fichiers viennent de `agent-control snapshot` (`scope: egui_framebuffer`). Les pixels enfants du navigateur CEF ne sont pas inclus. Aucune modification de composition n’a été faite; `timeline.dirty` était `false`. Aucun test automatisé n’a été exécuté.
