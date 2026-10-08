# Convertir les légendes CapCut — audit et proposition v5.10

## Sources observées

- Captures du build `gui-diagnostics`, 8 octobre 2026, viewport 1600 × 1000, SHA-256 binaire `655f8e8b3b69c98ba9acd06d5ddd0448d998897e5e377056b6164dc0c480eadd` : [projectless](../observations/build-current/module-reuse-current-v510-empty.png) et [fixture active sans run](../observations/build-current/module-reuse-current-v510-active.png). Voir le [manifeste](../observations/build-current/module-reuse-current-v510-manifest.json).
- Écran natif : `native/track-content-desktop/src/app/module_router.rs`.
- Hydratation et vérification des reçus : `native/track-content-desktop/src/app/capture_ui.rs::ensure_caption_conversion_result_loaded`.
- Descripteur du module et actions : `native/track-content-desktop/src/tool_catalog.rs`, `tools/agent-script-registry.mjs`, `tools/capcut-caption-conversion-service.mjs`.
- Ancienne proposition projectless : [v5](../v5-focus-workspace/native/module-reuse.png).

Les captures viennent de deux profils temporaires isolés. Le profil actif contient seulement la fixture `gui-fixture` / `GUI-FIXTURE-DRAFT`, le titre `Diagnostic natif — fixture synthétique`, la révision 1, source `native`, sans médias ni run de conversion. Aucune commande, écriture CapCut, confirmation Desktop, sauvegarde, opération SQLite, export ou décision humaine n’a été déclenché. Le manifeste conserve `actionParityTested: false`.

## Code comparé à la capture

| Contrôle ou état | Correspondance avec le code |
|---|---|
| Garde sans projet | Le contexte indique `projectId : aucun` et `draftId : aucune liaison`. Les messages exacts disent que le module demande un projectId et que le parcours exige aussi un draftId CapCut explicite. `Changer le projet actif…` mène à Projets. Les deux actions restent visibles. |
| Contexte actif | La capture affiche `projectId gui-fixture`, `draftId GUI-FIXTURE-DRAFT`, le titre synthétique, révision 1 et source `native`. Le titre/cible sont uniquement diagnostiques. |
| Inventaire | `Réglages, actions et limites recensés` est replié par défaut. Son contenu est l’inventaire du catalogue (settings, préflight, actions web, outputs, erreurs, moteur et statut natif), pas un formulaire de paramètres supplémentaire. |
| Précontrôle | ID `capcut.caption-conversion-preflight`, titre `Précontrôler la conversion des légendes Pro`, risque lecture seule. Il vérifie CapCut fermé, les marqueurs Pro, une piste standard déjà convertie et le draft exact. |
| Conversion | ID `capcut.caption-conversion-apply`, titre `Convertir les légendes Pro en textes standards`, écriture réservée à la confirmation Desktop. Le service crée une piste de textes standard de façon idempotente, sauvegarde les miroirs source, masque les segments Pro puis vérifie les miroirs et préserve les autres pistes. |
| Résultat vide | `Résultat natif · précontrôle et conversion` dit exactement de lancer l’une des commandes ci-dessus et que le run sélectionné sera consultable à son retour. Il n’existe encore aucun reçu; la maquette n’invente donc aucun rapport, sous-titre, nombre de segments, sauvegarde ou statut de réussite. |
| Résultat après un run | Le code peut montrer le JSON du préflight ou du reçu; `already_applied` reste consultable sans nouvelle écriture. Pour une conversion, le rapport doit être sous les sauvegardes CapCut Desktop, être un fichier ordinaire `conversion-result.json` de moins de 4 Mio et correspondre au reçu, à l’opération et au draft lié. Le résultat enregistré génère une opération et un artefact SQLite. Les actions d’ouverture du rapport/de sauvegarde et de réessai d’enregistrement sont conditionnelles au reçu ou à l’erreur. Ces états ne sont pas capturés ici. |
| Identifiant du module | `Copier l’identifiant du module` est visible dans les deux états et copie `reuse`. |
| État natif | Le statut reste `adaptateur natif partiel`; l’essai sur copie réelle et la validation visuelle GUI sont explicitement encore requis. Les tests sur fixtures du moteur ne sont pas présentés comme validation GUI. |

## Proposition v5.10 et revue de l’image

![Console active](native/caption-conversion-active.png)

![Garde sans projet](native/caption-conversion-needs-project.png)

La nouvelle hiérarchie commence par une carte horizontale de trois étapes, place les gardes du brouillon à droite, le panneau de résultat vide sous le parcours et les deux commandes natives en bas. Les quatre critères du préflight sont affichés comme exigences à vérifier, avec des marqueurs non cochés : aucun succès n’est affirmé. La garde projectless expose ses deux identifiants, les deux avertissements exacts et l’action de navigation avant de conserver les mêmes commandes natives et l’espace de résultat.

Revue image–code–capture : tous les textes, valeurs, actions, gardes, états de résultat vide et le bouton de copie visibles correspondent au code ou au registre. Les actions sont conservées une seule fois chacune; précontrôle reste distinct de l’écriture. Aucun sous-titre ou reçu n’est dessiné. La palette graphite/cuivre distingue ce poste de conversion du studio de captures, tandis que le shell natif reste commun.

Le [générateur déterministe](generate_caption_conversion_v510.py) compose les deux images avec le texte exact. Ce sont des propositions statiques, pas des captures d’interaction ni des changements de l’application. Les états après préflight, conversion, doublon déjà converti, erreur de sauvegarde, reprise d’enregistrement, ouverture de rapport, copie de l’ID et historique SQLite restent à auditer. La refonte globale demeure en cours; React métier `/tools` est explicitement exclu.
