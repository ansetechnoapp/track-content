# Redimensionnement des panneaux verticaux — 4 novembre 2026

La demande ajoute la prise à la souris sur les séparateurs rouge de part et d’autre de l’aperçu en **Montage vidéo**. La [spécification](implementation-spec.md) compare la capture utilisateur et le code, puis décrit la portée et les points de revue.

- [Capture utilisateur de référence](baseline-user-capture.png) — 1919 × 1030, build non identifié.
- [Maquette déterministe avant code](proposal-wide-hover.png) — la capture d’origine est conservée et les deux prises sont annotées dans leur état survolé.

La fenêtre live observée le 4 novembre était sur **Frame sélectionnée**; elle n’a pas été modifiée. La capture utilisateur reste donc la référence de disposition pour cette interaction, sans affirmation qu’elle provient du binaire source courant.

## Implémentation et captures post-build

Les deux séparateurs sont désormais déplaçables dans la disposition large **Montage vidéo**. La capture [large, 1920 × 1028](post-build/montage-video-large-1920x1028.png) montre l’état au repos; la capture [compacte, 980 × 780](post-build/montage-video-compact-980x780.png) confirme que la disposition compacte conserve ses onglets. Les manifestes JSON correspondants accompagnent ces images.

Build diagnostics réussi le 4 novembre 2026 : bundle `ea3e8a0e24180940b36df9569a8f40a666f4c63673b6afe8ea267c2029121975`, SHA-256 exécutable `389a4d84b935d66d75528f3ff3978c6949b027a2e6bcc8885465f413e955a77a`. Le bundle n’a pas été activé dans le raccourci de l’application. Le build a signalé trois avertissements dans `composition_editor.rs`, `flow_browser/embed.rs` et `storage.rs`, hors des fichiers de cette modification.

Les deux vues ont été capturées avec un projet synthétique sans révision persistée. L’aperçu vidéo est noir dans ces captures; elles servent à contrôler la composition de l’interface, pas le rendu média. Après la première revue, les traits neutres des poignées ont été agrandis et éclaircis pour être plus faciles à repérer. Un diagnostic dans une fenêtre synthétique du bundle `e79342ed85a1d86628bddd92149b7d07147aef60ea1c382ade3650ae045b0d0f` a exercé séparément les deux poignées : le panneau gauche et l’Inspecteur changent de largeur et gardent leur réglage après relâchement. Les captures [avant](post-build/drag-diagnostic-2026-11-04/before-drag-1280x820.png) et [après](post-build/drag-diagnostic-2026-11-04/after-drag-1280x820.png), ainsi que leur [manifeste](post-build/drag-diagnostic-2026-11-04/manifest.json), conservent cette preuve. Le diagnostic ne qualifie pas chaque butée, le redimensionnement de fenêtre, la souris physique ou la fenêtre réelle de l’utilisateur. Aucun test automatisé n’a été ajouté ou lancé; les revues indépendantes du code et de l’apparence n’ont pas relevé de défaut bloquant.
