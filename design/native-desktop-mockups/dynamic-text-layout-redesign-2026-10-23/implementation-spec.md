# Texte dynamique — spécification et revue d’implémentation

## État de référence conservé

- **Écran :** module natif dynamic-text, fenêtre 1280 × 820 px.
- **Propriétaire et routage :** src/app/module_router.rs → src/app/dynamic_text_ui.rs::dynamic_text_module_screen; modèle dans src/dynamic_text.rs.
- **Projet et brouillon :** Une minute pour commencer, révision 1, source d1; projectId projet-3f424433-6d23-4ac7-8b78-56d34be295d7; draftId CapCut 94D1C057-99FA-46BF-B50E-5E0D52FBC705.
- **Valeurs observées :** Aperçu · 540 × 960; 30 fps · 9:16; template et titre Sous-titre propre; texte Voici une idée claire à retenir; 31 / 5 000 caractères; durée 30 secondes; progression activée; accent #c9f467; zone sûre lower; maximum 2 ligne(s). L’aperçu statique montre le titre, le premier cue Voici et la barre de progression.
- **Avant :** captures live panneau masqué/ouvert sous baseline-live-panel-hidden.png et baseline-live-panel-open.png; viewport 1280 × 820; même projet et même draft. Le bundle avant est db2e3dcdd2282d531608f945e59222958a0f45836bfc86f69753224f7587c9f0.

## Disposition implémentée

Le module choisit la disposition à partir de ui.available_width(), avec un seuil de 1 120 points. Elle suit le redimensionnement réel de l’espace natif et ne dépend pas directement de l’état du dock.

### Panneau droit masqué — largeur de contenu supérieure ou égale à 1 120 points

1. **Édition :** qualité du MP4, format, template, titre, texte et compteur, puis rythme et apparence.
2. **Scène :** aperçu natif vertical 9:16, titre, premier cue, indicateur de progression et avertissement d’aperçu statique.
3. **Contrôle et sorties :** précontrôle, cues synchronisés repliés, copie/enregistrement SRT et JSON, création de la demande MP4 et bloc Rendu MP4.

La capture post-build panneau masqué montre les trois colonnes simultanément. Le rendu reste celui du draft; aucun MP4 n’est simulé.

### Panneau droit affiché — largeur de contenu inférieure à 1 120 points

Dans la largeur native observée d’environ 421 px, réglages et scène restent côte à côte. Rythme et apparence, précontrôle, cues, exports et rendu suivent dans le flux vertical défilable. La capture post-build ouverte montre la rangée sans chevauchement; la capture post-build défilée montre les commandes placées sous elle.

La largeur de la scène est limitée par l’espace disponible, avec un minimum de 112 et un maximum de 240 points. Le dock Chromium et son raccourci Ctrl+J restent dans le shell existant.

## Commandes et états préservés

| Contrôle | Action et garde conservées |
|---|---|
| Contexte du projet, projectId, draftId CapCut | Valeurs du projet actif; Changer le projet actif… ouvre Projets. |
| Qualité du MP4 | Aperçu 540 × 960 ou Rendu final 1080 × 1920; changement invalide demande, précontrôle et action de rendu en cours. |
| Template | Sélecteur des six templates et description; le template continue d’appliquer ses valeurs au draft. |
| Titre et texte | Limite titre de 160 caractères, limite texte 5 000 caractères, jusqu’à 400 cues, rafraîchissement et persistance du draft. |
| Durée, progression, accent et zone sûre | Même plage de durée, mêmes valeurs et réglages du template; une modification persiste le draft et invalide la demande/précontrôle périmés. |
| Aperçu natif | Représentation statique des réglages, pas un résultat MP4; note statique conservée. |
| Précontrôle et cues | Mesures et bloqueurs calculés par le domaine; table Début, Durée, Rôle, Texte repliée par défaut. |
| Copier le SRT / Copier le manifeste JSON | Copie les sorties du draft courant. |
| Enregistrer SRT + manifeste dans les résultats | Activable quand le précontrôle est prêt, qu’un projet actif existe et qu’aucune sauvegarde n’est en cours. |
| Créer la demande et préparer le précontrôle du MP4 | Activable quand le précontrôle est prêt, qu’un projet existe, qu’aucun rendu n’est actif et qu’aucune demande n’est en cours. |
| Rendu MP4 | Le rendu final conserve la confirmation Desktop et le bail partagé heavy-render; le plan allowlisté suit le précontrôle moteur réussi. |
| Erreurs, notices, résultats, artifact preview, reprises et formulaire d’action | Restent conditionnels dans le flux sous la disposition responsive. |

Aucune demande de rendu, sauvegarde SRT/JSON ou action de production n’a été déclenchée pendant la capture.

## Preuve après build

- Bundle actif observé dans latest.json et dans le chemin exécutable du processus : `a29a3a4b8da57e0d81ae10f05aa7d8aed4292b7656ef7487e62f7608c95d14f9`.
- Exécutable SHA-256 : `02966a0cf7c5a81fb977194fa922a054b0edf552319588e67d646491605fc7cf`; bundle déclaré le 2026-10-23T19:28:13.960Z.
- Session Desktop : `e80433ba-1e79-47c1-bcb0-42a322916284`; PID 22888; projet, draft et viewport vérifiés dans le snapshot.
- Panneau masqué : post-build-panel-hidden.png, SHA-256 `ba1502f8e07cb9d636555d0f43545ee8af1da0ab048d1d3a51c212cb66cdcd62`.
- Panneau affiché : post-build-panel-open.png, SHA-256 `b106c6e28480297cc164922956e1de82e2eab9cc5f59ab6b465b96e753e76951`.
- Panneau affiché, flux défilé : post-build-panel-open-scrolled.png, SHA-256 `532e0b8442fe70a18cb50dd88d15ab252c6b133b9fc39eef79b3eebbef1dee77`.
- Le pointeur latest.json a ensuite avancé vers le bundle `2a3eb3faf3780c90e26c6e2a3b54b70e5fdba407a749f19730fa28f7d0abd23d`, construit le 2026-10-23T19:32:21.321Z (exécutable SHA-256 `a8476290f4524f94e2494b71db412348edd8fa0887a8d2d11760562df1a78984`). Le fichier dynamic_text_ui.rs avait été modifié à 20:26:20 (+01:00), avant les deux builds; les captures a29 montrent donc la même révision d’écran que le bundle le plus récent vérifié.
- Planche : before-after-live-four-states.png; les colonnes sont avant/après et les rangées panneau masqué/affiché.
- La capture native egui ne contient pas les pixels de la fenêtre enfant CEF. Le snapshot confirme toutefois l’état du dock et la largeur occupée; la capture prouve la disposition du shell natif, pas le contenu du site dans le dock.

## Contrôles effectués et limites

- Build-AgentUpdate.mjs --diagnostics : réussi; latest.json et le processus natif vérifiés pointaient sur le bundle a29a3a4b… au moment des captures.
- rustfmt --edition 2024 --check src/app/dynamic_text_ui.rs : réussi.
- git diff --check : réussi.
- Aucun test automatisé n’a été lancé. Les états d’erreur, de sauvegarde/rendu en cours, d’artefact enregistré et de précontrôle bloquant sont conservés dans le code, mais n’ont pas été exercés visuellement.
- Cargo a émis des avertissements dans plusieurs modules hors de cette mise en page; le nouveau rendu a été compilé.

Les maquettes déterministes pré-code restent archivées sous after-panel-hidden.png, after-panel-open.png et before-after-four-states.png. Les captures live du premier passage post-build d40 sont conservées sous `post-build-v1-*`. La preuve live finale post-build a29 est before-after-live-four-states.png.
