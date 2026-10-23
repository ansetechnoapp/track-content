# Texte dynamique — réorganisation responsive — 23 octobre 2026

**Statut : implémentée, compilée et capturée dans le Desktop natif.**

## Preuve visuelle avant / après

![Comparaison live : panneau droit masqué puis affiché, avant et après](before-after-live-four-states.png)

La première rangée compare le panneau masqué; la seconde, le panneau affiché. Chaque colonne conserve la même fenêtre 1280 × 820, le même projet et le même draft.

- [Avant — panneau masqué](baseline-live-panel-hidden.png)
- [Après — panneau masqué](post-build-panel-hidden.png)
- [Avant — panneau affiché](baseline-live-panel-open.png)
- [Après — panneau affiché](post-build-panel-open.png)
- [Après — panneau affiché, contenu défilé jusqu’aux contrôles](post-build-panel-open-scrolled.png)

Les captures **après** sont des PNG du framebuffer natif du bundle actif `a29a3a4b8da57e0d81ae10f05aa7d8aed4292b7656ef7487e62f7608c95d14f9`. Elles conservent le vrai shell, le projet Une minute pour commencer, les mêmes projectId/draftId et l’état du draft. Le panneau Chromium est visible dans les états ouverts; le contrôle live confirme `panel.visible: true`, puis `false`. La capture native egui ne contient pas les pixels de la fenêtre enfant CEF; elle prouve la largeur et la disposition du dock, pas le contenu web dans celui-ci.

Les anciennes images before-after-four-states.png et after-panel-*.png restent archivées comme **maquettes pré-code**. La planche before-after-live-four-states.png est la preuve post-implémentation.

## Changements réellement appliqués

- Le bandeau **Contexte du projet** regroupe maintenant le titre, la révision, la source, projectId, draftId CapCut et le bouton de changement de projet.
- À partir de **1 120 points de largeur de contenu** (panneau masqué à 1280 × 820), l’écran utilise trois colonnes : édition, aperçu vertical 9:16, précontrôle/cues/exports/rendu.
- En dessous de ce seuil (dock droit affiché, environ **421 px** de zone native), l’édition et l’aperçu tiennent côte à côte. Rythme, apparence, précontrôle, cues, exports et rendu restent sous cette rangée dans le défilement vertical.
- La taille de la scène 9:16 suit la largeur disponible; le dock peut toujours s’ouvrir et se fermer avec Ctrl+J.
- Les libellés, valeurs, sélecteurs, persistances du draft, gardes, confirmations Desktop et actions SRT/JSON/MP4 restent les mêmes.

La capture [panneau affiché, défilée](post-build-panel-open-scrolled.png) montre les réglages d’apparence, le précontrôle, les cues, les exports et le bloc de rendu sous la scène. Aucun rendu ni export n’a été lancé pour produire la preuve.

## Identité des builds et contrôles

- **Avant :** bundle db2e3dcdd2282d531608f945e59222958a0f45836bfc86f69753224f7587c9f0, fenêtre 00728961-98a9-4fd8-8b17-db9464773a1b, captures live 1280 × 820 avant la modification de la disposition.
- **Après :** latest.json et le processus live (PID 22888, session `e80433ba-1e79-47c1-bcb0-42a322916284`) pointaient tous deux sur le bundle `a29a3a4b8da57e0d81ae10f05aa7d8aed4292b7656ef7487e62f7608c95d14f9`; SHA-256 de l’exécutable `02966a0cf7c5a81fb977194fa922a054b0edf552319588e67d646491605fc7cf`. Build déclaré le 2026-10-23T19:28:13.960Z.
- **Build le plus récent vérifié ensuite :** le pointeur a avancé vers `2a3eb3faf3780c90e26c6e2a3b54b70e5fdba407a749f19730fa28f7d0abd23d`, compilé à 19:32:21.321Z, exécutable SHA-256 `a8476290f4524f94e2494b71db412348edd8fa0887a8d2d11760562df1a78984`. `dynamic_text_ui.rs` n’a pas changé entre les deux builds : sa dernière écriture était 20:26:20 (+01:00), avant les builds a29 et 2a3. La preuve image est capturée du bundle a29; le bundle le plus récent contient la même révision de cet écran.
- Build-AgentUpdate.mjs --diagnostics a compilé avec succès. rustfmt --check et git diff --check passent. Aucun test automatisé n’a été exécuté. Cargo a émis des avertissements dans plusieurs modules non concernés.
- Captures après a29 : panneau masqué SHA-256 `ba1502f8e07cb9d636555d0f43545ee8af1da0ab048d1d3a51c212cb66cdcd62`; panneau affiché SHA-256 `b106c6e28480297cc164922956e1de82e2eab9cc5f59ab6b465b96e753e76951`; panneau affiché défilé SHA-256 `532e0b8442fe70a18cb50dd88d15ab252c6b133b9fc39eef79b3eebbef1dee77`.
- Les captures post-build du premier passage d40 sont conservées sous `post-build-v1-*`; la présente planche emploie les captures finales a29, prises après relance du bundle vérifié.
- La revue des captures a corrigé la scène pour respecter exactement le ratio 9:16 et réduit le libellé de progression afin qu’il reste lisible dans la disposition compacte.

Le propriétaire est [dynamic_text_ui.rs](../../../../native/track-content-desktop/src/app/dynamic_text_ui.rs), routé par module_router.rs; le modèle reste dans src/dynamic_text.rs. Voir [la spécification de disposition, les actions préservées et les états non exercés](implementation-spec.md) et le [générateur déterministe de la planche live](render_live_comparison.mjs).
