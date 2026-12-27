# Continuer les découpes d’une timeline Studio

Ce parcours sert lorsqu’un utilisateur montre une ou plusieurs premières découpes puis demande de continuer sur le reste de la vidéo. Il s’applique aux séquences filmées, tutoriels, interviews, réactions, expériences et autres genres. Il ne suppose ni sujet ni rythme prédéfini.

## Comprendre l’exemple avant de continuer

Quand le contexte porte `workflow.kind: continue_timeline_cuts`, l’utilisateur a choisi **Continuer les découpes** dans le menu de partage. Le résumé collé dans le chat constitue alors la demande de poursuivre et d’appliquer les coupes, pas seulement de les analyser. Les identifiants `example_clip_ids` et `target_clip_ids` définissent le périmètre exact; ne le redemande pas à l’utilisateur.

1. Lire le résumé et le manifeste du partage local. Relever le `project_id`, le `composition_id`, la révision, la cadence (`fps`), les `clip_id`, les pistes, les bornes timeline et source, ainsi que les médias. Un bundle de sélection est un état figé, pas un journal des gestes; il ne dit pas nécessairement quelle commande a créé chaque frontière.
2. Relire l’état courant avec `editing-studio timeline show <project-id> <composition-id>`. Le partage est une capture figée : si sa révision diffère de l’état courant, utiliser le partage comme preuve des exemples et l’état courant comme base de modification. Ne pas appliquer un lot construit sur une révision ancienne.
3. Examiner le contenu de chaque côté des deux premières frontières : image avant et après, action, changement de plan ou de configuration; écouter le son lorsque la coupe peut dépendre d’une phrase, d’un bruit ou d’une continuité sonore. Une capture PNG apparaît dans le bundle seulement pour certains partages d’instant; lorsque `image` vaut `null`, utiliser les chemins média du manifeste pour inspecter les images aux points utiles. Les durées seules et deux timecodes seuls ne prouvent pas l’intention.
4. Résumer en une phrase la règle provisoire déduite des exemples, puis chercher cette même règle dans toute la source. Exemples de critères possibles : fin d’une action, changement de prise, étape d’une démonstration, interruption du propos ou transition entre sujets. Ce sont des hypothèses à vérifier, jamais des règles universelles.

Une sélection de deux clips contigus prouve qu’ils sont deux segments distincts; elle ne prouve pas à elle seule pourquoi l’utilisateur les a séparés. Si les exemples ne déterminent pas un critère cohérent et que plusieurs interprétations changeraient le montage, demander une seule précision ciblée. Sinon, avancer avec le critère le mieux étayé et le signaler brièvement.

## Repérer les frontières sans confondre détection et décision

- Utiliser les changements de scène automatiques comme une liste de candidats, pas comme une décision éditoriale. Une coupe caméra dans une interview peut ne pas devoir séparer le propos; une étape importante peut commencer sans changement visuel.
- Pour une source déjà importée dans la timeline native, utiliser `editing-studio timeline cut-candidates <request.json>` avec la révision courante, le clip vidéo cible et les identifiants des segments d’exemple issus de la même source. La commande renvoie leur géométrie et les changements visuels détectés dans le clip cible, sans modifier le montage. `source_us` conserve le timestamp brut du détecteur; `timeline_us` est converti selon la vitesse du clip puis aligné sur la cadence de la composition. Les IDs d’exemple doivent être explicites : le Studio ne sait pas encore quels splits précédents étaient ceux de l’utilisateur.
- Dans le paquet **Continuer les découpes**, chaque `target_clip_id` a été résolu par le Studio comme la suite vidéo contiguë des exemples sélectionnés, sur la même piste et la même source. Analyser chacun de ces clips et appliquer les splits étayés en un lot unique; ne pas étendre le périmètre aux autres clips de la composition.
- Les planches et outils `video.contact-sheets` existent déjà. L’entrée enregistrée `video.contact-sheets` résout toutefois un média explicitement sélectionné dans un brouillon CapCut lié. Ne pas la présenter comme une commande d’analyse générique des sources de la timeline native.
- Pour les passages parlés, vérifier les débuts et fins de phrases et préserver le sens. Pour les actions, vérifier le moment où l’action change réellement. Pour des plans déjà montés, utiliser les changements de plans comme candidats et vérifier leur rôle dans la continuité.
- Produire une liste compacte de frontières candidates avec le `clip_id`, le timecode source, le timecode timeline, l’indice visuel ou sonore et une confiance. Ne couper que les frontières soutenues par le critère déduit. Écarter les faux positifs dus aux mouvements rapides, aux flashes, aux changements d’éclairage ou aux changements de caméra sans changement de séquence.

Le détecteur natif applique le signal FFmpeg `scene > 0,35`, fusionne les repères espacés de moins de 500 ms et limite la réponse à 200 candidats. Il ne mesure pas la confiance sémantique. Les planches sont documentées dans [`contact-sheet-service.mjs`](../../../../tools/contact-sheet-service.mjs); son prompt de brief éditorial répond à un autre usage et ne doit pas servir de consigne de découpage Studio.

## Calculer les temps exacts

La commande `split` reçoit `at_us` en temps **timeline** absolu. Pour un candidat repéré au temps source `source_us` dans un clip vidéo, convertir d’abord en temps timeline :

```text
timeline_us = clip_start_us + (source_us - source_in_us) / playback_rate
```

Dans un bundle de clip, prendre `clip_start_us` depuis `bounds.start_us`, `source_in_us` depuis `source_bounds.start_us` et la vitesse depuis `parameters.playback_rate`. Dans les clips de `timeline show`, prendre les deux bornes dans l’objet du clip et lire `video_playback_rates[clip_id]`; utiliser 1 si aucune vitesse n’est définie. Pour une cible de plage, partir du clip complet de `target.clips[]`, pas de ses `source_overlap` et `timeline_overlap`, qui ne décrivent que la sélection. Vérifier le résultat dans les bornes du clip, puis l’aligner sur une frontière d’image de la cadence de composition (`fps.num / fps.den`). Ne pas arrondir les timecodes au centième ou au millième de seconde avant cet alignement. Si la source est à cadence variable ou si le timestamp du candidat est incertain, vérifier l’image au point de coupe et à l’image voisine; ne pas prétendre à une précision de frame que les données ne démontrent pas.

## Appliquer toutes les coupes en un seul lot

Les opérations `timeline edit` sont validées ensemble et sauvegardées dans une seule transaction avec `expected_revision`. Pour plusieurs coupes dans le même clip, trier ses `at_us` **du plus grand au plus petit** et utiliser le `clip_id` d’origine pour chacune : chaque coupe conserve la partie gauche sous cet ID, tandis que la partie droite reçoit un nouvel ID. Cet ordre évite de devoir deviner les ID créés pendant le lot. Les points de plusieurs clips peuvent être réunis dans le même lot; garder chaque groupe de clip en ordre décroissant.

Exemple, pour couper le même clip aux temps timeline 8 s, 16 s puis 24 s :

```json
{
  "project_id": "project-id",
  "composition_id": "composition-id",
  "expected_revision": 12,
  "expected_asset_hashes": {"asset-id": "sha256-du-manifeste"},
  "operations": [
    {"action":"split","clip_id":"original-clip-id","at_us":24000000},
    {"action":"split","clip_id":"original-clip-id","at_us":16000000},
    {"action":"split","clip_id":"original-clip-id","at_us":8000000}
  ]
}
```

Écrire la requête dans un JSON temporaire puis appeler une seule fois `editing-studio timeline edit <request.json>`. Pour chaque split vidéo, inclure `expected_asset_hashes` avec l’ID et le SHA-256 source issus du manifeste; le CLI vérifie que l’asset et le fichier local correspondent encore avant l’édition. Si la révision a changé, relire `timeline show`, reconvertir les points concernés et reconstruire le lot; ne jamais rejouer aveuglément une requête périmée.

Pour une demande de séparation en segments, employer `split`, qui conserve les images et le son. Une coupe ne signifie pas automatiquement retirer une plage : `delete` avec ripple modifie la durée et déplace le contenu des autres pistes. N’effectuer ces suppressions que si l’utilisateur les a demandées ou que le contexte les autorise clairement.

## Relire le résultat

Après la sauvegarde, relire `timeline show` et contrôler :

- la nouvelle révision et le nombre attendu de segments;
- que chaque nouvelle frontière correspond au critère constaté dans l’image ou le son;
- que les bornes source restent continues et qu’aucune durée n’a disparu lors d’un lot composé uniquement de `split`;
- que les autres pistes, leurs synchronisations et le début/fin de la composition restent cohérents.

Un contrôle structurel ne remplace pas une revue visuelle et sonore. Montrer les frontières incertaines à l’utilisateur plutôt que de transformer une détection en certitude.

## Mesurer le gain

Le temps de 48 minutes évoqué dans la conversation n’est pas un temps d’exécution vérifié dans les événements du Studio. Le partage de contexte consigne son heure de capture, pas le début et la fin d’une session de découpe. Ne pas annoncer un passage sous cinq minutes sans chronométrage comparable. `detector_duration_ms` mesure le détecteur. `analysis_duration_ms` mesure le travail d’analyse après la lecture initiale de la composition, pas l’invocation complète de la commande. Pour les prochains essais, consigner aussi des horodatages réellement observés du début de tâche, du premier aperçu utile et de la fin des modifications, ainsi que le nombre de corrections. Comparer les frontières corrigées, omises ou ajoutées à tort.
