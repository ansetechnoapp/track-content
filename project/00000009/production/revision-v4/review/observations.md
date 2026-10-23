# V4 — revue du 18 octobre 2026

État courant : planche révision 20 validée humainement; aperçu et master v4 encodés. Historique de préparation ci-dessous.

- Composition : `baca987f2e413e4bae611153f50f2dd2ab564e925dcc187d16bfd7c4ec2c09fc`.
- Manifeste : `e921ea88a35d75c55eaf227493672ad1dd6ce31690c91285a4656da1db0c4632`.
- Partition : 60 lignes seconde par seconde dans partition.json et storyboard.md; 12 images de la composition courante contrôlées par empreinte dans frame-index.json.
- Contrôle des images : superposition RÉSULTAT/RESPIRE corrigée, pages AVANT/APRÈS explicitées, contraste orange renforcé, faces du cube rendues opaques.
- Trois B-rolls v3 conservés. Narration Vivienne v2 approuvée conservée (SHA bf6150172d79cf360a952ebe786195241de09d1cafcd83753c2b0646b329b157).
- Mix préparé : PCM stéréo 48 kHz, 60 s, moyenne mesurée −23,4 dBFS, maximum −6,2 dBFS. Les sons graphiques sont générés localement. Ces mesures ne remplacent pas une écoute.
- Limite : les images ne prouvent ni le rythme ni la fluidité ni la synchronisation perçue. Lecture intégrale silencieuse et avec son à faire après encodage autorisé.
- Incident : quitter Outils web suspend la surface WebView2 utilisée pour les exports. Les exports interrompus ont été repris après retour dans Outils web.
- Dépôt initial refusé : le contrat natif interdit de renommer les scènes existantes. Les cinq titres historiques sont donc conservés comme identités; la direction visuelle précise le titre V4 courant. Les images, intentions et plans de mouvement des 12 scènes sont nouveaux. Le reçu final confirme leur correspondance.
- Remise vérifiée : reçu studio-review.json.studio-receipt.json, 12 images, révision 20; capture native observée, bon projet et commande de validation visibles. L’ancienne validation de révision 7 est invalidée.

## Validation et aperçu — suite

La validation humaine porte maintenant sur la révision 20. Aperçu encodé : `production/canvas-webcodecs/renders/b9dc1a0f-0bdd-46b1-be88-c72ae5cefad9-preview.mp4`, 540×960, 30 FPS, 1 800 images, 60 s, H.264/AAC stéréo 48 kHz. SHA-256 : `7dd1dddce126d8ea70e67560ed9e6f10447ac2e9ab09799de74f85ff506d7033`. Décodage intégral réussi par le runner. Rapport conservé dans preview-render-report.json.

Inspection : planche extraite du MP4 à une image par seconde (preview-seconds.png), progression des objets et raccords visibles sur toute la durée. Cela reste un échantillonnage; aucune lecture réelle intégrale avec écoute n’est attestée par ces images. Le premier master a été interrompu après 451 images quand la page intégrée s’est fermée; relance après réactivation d’Outils web.

## Master encodé

Fichier : `production/canvas-webcodecs/renders/7eb3358a-8979-47b1-90d8-09704f5fd1bb-final.mp4`.
SHA-256 : `7fac034cdb249d822000593a18e2a13e72d4ed957798f86e212d445040513d08`.
1080×1920, 30 FPS, 1 800 images, 60 s, H.264 High, AAC stéréo 48 kHz, BT.709. Rapport final conservé dans final-render-report.json. Décodage intégral réussi. Planche final-seconds.png extraite du master et inspectée, 60 images sur toute la durée. Revue intégrale à vitesse réelle avec écoute non attestée; aucune validation artistique finale n’est revendiquée.

Remise Studio vérifiée : rendu « Une minute pour commencer — Refonte v4 », render_id 98f1f671-6c12-4058-88b7-6040b19e1ef2, version b966e145-b04d-44c8-afed-adc66291030f. Empreinte identique au master. Rendu sélectionné dans la bibliothèque puis lecteur ouvert; première image observée pendant l’indexation. Reçu video-review.json.studio-receipt.json.

