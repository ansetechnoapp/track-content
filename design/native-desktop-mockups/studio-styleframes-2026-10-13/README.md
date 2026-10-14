# Studio de montage — planche de conception et retour agent

**13 octobre 2026 · proposition d’interface avant implémentation.** Les références dessinées sont fictives et illustrent le besoin décrit par l’utilisateur : examiner les images finies et leur intention avant l’animation, puis transmettre des corrections liées à l’image à l’agent.

## Maquettes

- [Planche remplie — 1920 × 1080](styleframes-board-1920x1080.png)
- [Annotation — 1600 × 1000](styleframes-annotation-1600x1000.png)
- [Comparaison de correction — 1600 × 1000](styleframes-correction-1600x1000.png)
- [Disposition compacte — 980 × 680](styleframes-compact-980x680.png)
- [Notes d’implémentation](implementation-notes.md)
- [Script déterministe](render_mockups.py)

Le parcours est planche → retour lié à une révision → proposition agent conservant l’historique → décision humaine → validation de toute la planche avant animation. Les exigences de persistance et les commandes agent restent décrites dans l’implémentation; les images seules ne prouvent pas l’intégration.
