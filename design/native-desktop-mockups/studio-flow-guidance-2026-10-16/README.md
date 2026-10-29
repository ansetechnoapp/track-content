# Parcours clair vers l’animation — 16 octobre 2026

**Archive historique :** l’accès **Ouvrir la conversation Agents** décrit ci-dessous a été retiré le 28 octobre 2026. Le Studio propose désormais le partage local d’un instant ou d’une sélection, sans envoi automatique; voir [`agent-context-share-2026-10-28`](../agent-context-share-2026-10-28/README.md).

## Demande

L’utilisateur ne savait pas ce que faisait le bouton rouge après le clic et pensait que le champ **Commentaires** (flèche verte) était obligatoire pour passer à la suite.

## Preuve de départ

Le build natif actuellement chargé affiche le Studio à 1920 × 1005, projet actif « Une minute pour commencer », planche r7 approuvée et **Frame sélectionnée**. La comparaison code/capture confirme les deux états transmis : le bouton rouge enregistre l’approbation et affiche une notification, tandis que **Publier le retour** reste désactivé quand le texte est vide. Aucun de ces deux mécanismes ne lance le rendu. Voir [la spécification et le mappage des commandes](implementation-spec.md).

Les captures pré-code sont [Frames de conception](baseline-board-approved-egui.png) et [Frame sélectionnée](baseline-frame-review-egui.png). Leurs empreintes SHA-256 sont respectivement `33ec83e9b1c73dee7ac818c3690e876f3efa64055af8d6624de42219e9344733` et `86cc20536c06efa0d464a0293abf910cc633f7008eb703e055172990edd0fc0c`.

## Direction

- Après approbation, montrer une prochaine étape persistante et préciser que la validation autorise la préparation, mais ne lance pas le rendu.
- Indiquer que les retours sont facultatifs.
- Ajouter un accès direct à l’onglet **Agents** existant depuis les deux états; le bouton n’envoie pas de commentaire et ne lance pas le rendu.

![Proposition après validation de la planche](proposed-approved-board.png)

![Proposition du panneau de retour facultatif](proposed-optional-feedback.png)

Les images proposées sont des maquettes déterministes composées sur la capture live. L’implémentation compilée porte ces indications dans le Studio : état de validation persistant, consigne de préparation dans Agents, accès nommé **Ouvrir la conversation Agents** et retour marqué facultatif. Le build diagnostic a l’empreinte SHA-256 `1262848148cd5b6a25a658aeffb5d5a44f7dab55ca31c85bec0e868e9d440808`; il a aussi été activé comme exécutable debug par défaut.

Les captures egui post-build [Frame sélectionnée](postbuild/frame-review-synthetic.png) (SHA-256 `aef24fa2699395a686f0385be34170a121e111982a30a3f280afe84a0b9348b6`) et [Frames de conception](postbuild/design-board-synthetic.png) (SHA-256 `4eedf4caf5a78679b18b22e14bd45c6c06fa431db0049b7addbb6a934cc2a87e`) ont été prises à 1920 × 1080 dans un profil isolé. Elles confirment le panneau **FACULTATIF**, le nouveau libellé et la consigne; leur projet synthétique ne contient pas de planche ni d’approbation. Elles ne montrent donc pas le bouton activé ni ne valident un clic métier. La fenêtre utilisateur n’a pas été redémarrée et garde l’ancien build en mémoire; le nouveau parcours apparaîtra au prochain lancement. Les limites et le contrôle du branchement sont détaillés dans [la spécification](implementation-spec.md).
