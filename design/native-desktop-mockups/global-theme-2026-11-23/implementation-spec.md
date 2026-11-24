# Spécification — thème global natif

## Contrat

Il n’existe qu’un choix d’apparence global. **Clair** et **Sombre** appliquent chacun leurs couleurs à toutes les surfaces d’interface natives. **Automatique** délègue à l’apparence système. Le réglage est chargé/sauvegardé comme préférence locale et ne modifie ni les projets ni leurs contenus.

## Surfaces concernées

- La barre de titre et ses menus dessinés par egui.
- Les onglets et la navigation globale.
- Les panneaux et formulaires des écrans principaux, dont Paramètres.
- La Sidebar du Studio, ses contrôles, ses panneaux et la timeline.
- Le dock partagé, quel que soit l’onglet actif.

Les couleurs de média importé, de pages web affichées dans le navigateur intégré et de l’aperçu vidéo sont du contenu affiché; elles ne sont pas recolorées avec le chrome natif.

## Palette

Les rôles communs sont fond d’application, bandeau, panneau, panneau élevé, canevas, entrée, séparateur, texte principal, texte secondaire, accent, sélection et survol. Le Studio lit ses jetons de surface et de texte selon le mode actif au moment du dessin. Les clips, prises audio et marqueurs gardent leur distinction sémantique; leurs variantes claires évitent les tons sombres peu lisibles sur le canevas clair.

## Propriétaires

- `src/ui_theme.rs` résout Clair/Sombre/Automatique et fournit les visuels communs.
- `src/app/shell_ui.rs` utilise ces visuels pour la barre de titre.
- `src/app/studio_shell_theme.rs` fournit les rôles de la Sidebar et des contrôles Studio.
- `src/app/editing_studio_theme.rs` fournit les variantes de la palette Studio.
- `src/app.rs` et `src/app/work_panel_ui.rs` utilisent les rôles de canevas partagés autour du Studio.

## Validation visuelle réalisée — 23 novembre 2026

L’audit a repéré et corrigé des couleurs fixes dans les en-têtes des pistes Visuels, les titres de carte, les badges A/B, les états d’erreur/avertissement et plusieurs commandes de timeline dans le Studio. Le bundle `gui-diagnostics` final a été compilé avec l’identifiant `fde3f5923d9c76dc9b65bd3fe99ef64bd520cc07e57395e7de03307a11575cf0` et le SHA-256 d’exécutable `ea98e26126d7e93ed658716380d72285ab8bf122ad4087288bb381d91497dffb`. Ce binaire de diagnostic n’a pas été activé.

Les dix captures ci-dessous font 1920 × 1028. Chaque manifeste indique le même SHA d’exécutable, `visualInspectionComplete: true` et `fixtureRevisionUnchanged: true`.

| Surface | Capture | SHA-256 |
|---|---|---|
| Paramètres — clair | [PNG](implementation-captures-audit-final-v2/settings-light/settings-theme-light.png) | `15342b08690917b9d9a725843349dfa171e333422e92b7d8da9579189ce6c7cb` |
| Paramètres — sombre | [PNG](implementation-captures-audit-final-v2/settings-dark/settings-theme-dark.png) | `d699f053b08c4f1e7beb93dedcf91fcff4feed7656610e51e350362b22006c75` |
| Studio — clair | [PNG](implementation-captures-audit-final-v2/studio-light/editing-studio-theme-light.png) | `0d7e41f3fe9d8df7fd4bf9a2bbc16d29174a59f0d8f275486d73a741806e3822` |
| Studio — sombre | [PNG](implementation-captures-audit-final-v2/studio-dark/editing-studio-theme-dark.png) | `9cb4a3e270f2a151c654313c2ebfb3bf265393493c977a3f6a722b80709f255e` |
| Visuels du script — clair | [PNG](implementation-captures-audit-final-v2/script-visuals-light/editing-studio-script-visuals.png) | `c9f2fbabf8d84326a99db426854e77c9a5903aa352d929ea47477bc43f8fe101` |
| Visuels du script — sombre | [PNG](implementation-captures-audit-final-v2/script-visuals-dark/editing-studio-script-visuals.png) | `f5ae364669d78fb832ad27b7742046d6c37188f3ddbd9da5ceb07b9da414d60a` |
| B-roll — clair | [PNG](implementation-captures-audit-final-v2/broll-light/editing-studio-montage-video.png) | `619cf5e57c6efe92d703252332dfe3d9fa66c825e7c6e197b9b7f13dfa908688` |
| B-roll — sombre | [PNG](implementation-captures-audit-final-v2/broll-dark/editing-studio-montage-video.png) | `e019f9417b74f4d943f85215f336f15f4d48bcf3318747b63ff79f1f2cea331e` |
| Audio — clair | [PNG](implementation-captures-audit-final-v2/audio-clean-light/editing-studio-audio.png) | `7b25458a3b3e4fd01d063fccb3428523809a865045b5f37f29a4f878754756a4` |
| Audio — sombre | [PNG](implementation-captures-audit-final-v2/audio-clean-dark/editing-studio-audio.png) | `d88d07d2facc49091ef6b20a8e35ead9f0e2c0961757f23e40f34cb1244d2d54` |

L’inspection visuelle confirme que la barre de titre, les onglets, la navigation, les panneaux, les pistes et le dock changent ensemble dans les captures des deux thèmes. Les médias synthétiques sont temporaires et ne modifient aucun projet. La syntaxe du captureur a été vérifiée et le build diagnostic a réussi; aucun test automatisé ni build Release n’a été lancé. Le choix **Automatique** suit le thème Windows selon le code, mais n’a pas fait l’objet d’une capture distincte.
