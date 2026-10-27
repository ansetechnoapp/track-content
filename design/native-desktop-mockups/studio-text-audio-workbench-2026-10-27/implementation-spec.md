# Spécification — Atelier Texte & audio

## Contrat d’écran

1. Ajouter `Texte & audio` après `Timeline` dans la navigation Studio. Renommer aucune vue. Le nouvel onglet reste visible même quand aucune composition n’est chargée.
2. Toujours appeler `ensure_loaded` avec le projet actif avant de lire la composition. La sélection locale de vue et de panneau est indexée par `project_id`; à un changement de projet, effacer la sélection de passage/mot si son identifiant n’existe pas dans la nouvelle composition.
3. Avec une composition active, la barre haute donne son nom, son état de sauvegarde, les actions déjà partagées du Studio et le curseur commun. Le corps a un rail **Script**, un aperçu, un **Inspecteur** et la partition temporelle.
4. À partir de 1180 points de contenu, allouer environ 20 % au script, 52 % à l’aperçu, 28 % à l’inspecteur. Borner chaque largeur à un minimum utile et laisser le séparateur partagé. Sous ce seuil, conserver l’aperçu au centre et présenter un seul panneau latéral. Deux boutons nommés **Script** et **Inspecteur** ouvrent celui choisi; le second ferme le premier. La partition demeure visible et défilable horizontalement.
5. Sans composition, montrer le titre **Prépare le récit avant de le mettre en mouvement**, une explication courte, **＋ Nouvelle composition vide** et **＋ Importer une vidéo…**. Appeler les méthodes existantes `create_blank` et `request_video_import`; ne pas créer une seconde voie de persistance.
6. L’inspecteur a exactement les sections **Compréhension**, **Texte & mouvement**, **Son**, **Revue**. La sélection et le playhead sont distincts : cliquer une phrase, un groupe, un mot ou un clip sélectionne l’élément et place le playhead à son début; un déplacement explicite du playhead ne change pas la sélection.
7. Utiliser les couleurs, espacements, boutons et rayons du thème Studio existant. Les états de passage sont représentés par libellé et forme/contraste, jamais par couleur seule.

## Données et modèle de composition

Étendre la sérialisation de `Composition` par défaut-initialisée afin de conserver les compositions antérieures, mettre à niveau le numéro de schéma avec migration de version 3 et garder l’actuel contrôle `revision`.

- `TextAudioStudio` conserve le script source/version, des passages à identifiant stable, un texte source par passage, son intention, les mots/groupes à mettre en relief, les notes de placement, les clips liés et l’état de revue.
- Chaque segment de texte a un identifiant stable, le texte exact, ses bornes temporelles explicites et son groupe de lecture. Un temps importé est distingué d’un temps estimé; l’interface et `check` exposent ce statut. Aucun modèle ni transcription automatique n’est ajouté.
- Les descriptions visuelles se rangent dans des `TextTreatment` optionnels par clip : rôle (`narration`, `subtitle`, `graphic`), police et poids, alignement, interligne, espacement, largeur, retour à la ligne, contour, ombre, fond/cadre. Les compositions v3 obtiennent un traitement neutre qui reproduit la mise en forme actuelle.
- Les ancrages décoratifs identifient le clip et la plage de texte; leur rectangle est recalculé à partir des mesures PixiJS de la police et des retours réellement rendus. Une ancre invalide est signalée au lieu de se détacher silencieusement.
- Les animations textuelles identifient le clip et optionnellement un groupe ou mot. Elles stockent les clés éditables des propriétés position, échelle, rotation, opacité et révélation; leurs contributions se composent en coordonnées clip → groupe → segment.
- Les clips audio gardent leur gain et fondus existants. Des enveloppes de gain bornées en temps, une atténuation musique/voix déclarative, un ancrage SFX (`passage`, `segment`, `time`) et des liens du passage complètent le document.
- `review_records` garde les observations, problèmes ouverts/résolus et la révision de composition à laquelle elles se rapportent. Le statut `reviewed` est une déclaration d’agent/auteur, pas une approbation utilisateur; si le script, l’ancrage ou la composition liée change après revue, faire repasser le passage à `À revoir`.

Les lots d’édition travaillent sur un clone, valident tout le résultat, puis sauvegardent une seule fois avec `expected_revision`. Une opération invalide ou une composition périmée ne publie aucune partie du lot. Les coupes/déplacements/suppressions de clips mettent à jour les temps liés aux clips; si un segment script ou une plage liée ne peut plus être transposée sans ambiguïté, conserver la donnée et produire un diagnostic réparable.

## Rendu et comportement de scène

- Le renderer reçoit le même document et un temps absolu en microsecondes pour chaque appel; il ne dépend ni du ticker, ni de l’ordre des images, ni du temps mur.
- Les traitements texte neutralisés conservent l’aspect des clips existants. Les nouvelles fontes sont résolues depuis la liste locale vérifiée; une fonte absente donne un avertissement et conserve le fallback actuel.
- Mesurer lignes et mots après application de la fonte, de la chasse, des paragraphes et du wrapping. Les cadres, surlignages et flèches suivent ces bornes. Valider les marges de composition, le contraste et les chevauchements sans tasser ou réécrire le texte.
- Les six recettes ajustables sont `fade`, `slide`, `group_reveal`, `word_reveal`, `word_emphasis`, `frame_reveal`. Une recette crée des paramètres et clés ordinaires et reste modifiable comme toute autre animation. Valeurs initiales à 30 i/s : entrée compacte 12 images, entrée de groupe 18 images, décalage par groupe 3 images, accent 4 images, puis maintien. Convertir en temps/fréquences de la composition; protéger opacité et progression contre les overshoots.
- Sur les révélations, le maintien commence quand tous les mots utiles sont lisibles. Le stagger suit l’ordre de lecture. L’animation du contenu est dirigée par une propriété composée, sans alterner plusieurs propriétaires de la même coordonnée.
- La musique s’atténue sous le signal de voix actif avec enveloppes reproductibles; les effets restent des clips audio importés et leur sélection ne lance jamais de téléchargement. Calculer les niveaux sur le signal rendu et en faire un diagnostic, pas une décision créative.
- L’aperçu, le rendu final et le contrôle de frame utilisent la même évaluation. Chercher les frames dans n’importe quel ordre doit redonner exactement la même pose.

## CLI agents

Ajouter `editing-studio text-audio capabilities|show|edit|check|preview|review` au routeur et au catalogue déjà exposés par `agent capabilities editing-studio` et `tool editing-studio`.

- `capabilities` donne le schéma/opérations pris en charge, leur version, les limites et un exemple.
- `show <project_id> <composition_id>` renvoie révision, script, passages, segments, traitements, liens, ancrages, paramètres effectifs et revue. La sortie est paginée/bornée en longueur pour les textes longs.
- `edit <request.json>` exige `schema_version`, `project_id`, `composition_id`, `expected_revision` et `operations[]`. Le lot ne reçoit que les opérations typées; le shell, le chemin source arbitraire, le JSON brut de composition ou une écriture directe de la base sont refusés. Les opérations couvrent création/mise à jour/suppression de passages, segments, traitements, ancrages, presets et données de revue.
- `check <project_id> <composition_id>` est en lecture seule. Retourner diagnostics avec code, gravité, élément, bornes et explication : référence manquante, segment temporel hors plage, ancre invalide, texte hors cadre, chevauchement, opacité/clé invalide et maintien de lecture trop court. Inclure niveau audio mesuré seulement après rendu de la plage; distinguer avertissement structurel et revue de qualité.
- `preview <request.json>` valide l’identité et la révision avant d’enqueue un job borné de preview et des frames ciblées. Le job retourne un identifiant, progression, annulation et chemins de sortie nouveaux. Garder la fenêtre réactive et abandonner un résultat si projet/révision ne correspond plus.
- `review <request.json>` ajoute des observations/résolutions à la révision examinée. Il ne rend pas silencieusement un passage « Revu » : cette action est explicite dans le lot et reste invalidée par toute modification dépendante.

L’import de médias demeure la voie existante (FFprobe, empreinte, scheduler). Si la sauvegarde échoue après import du fichier asset, supprimer le fichier importé seulement si l’empreinte et l’absence de référence le confirment; conserver l’erreur primaire si la compensation échoue.

## Finition et critères d’acceptation

- Préserver l’aspect effectif v3 sans nouveau traitement, puis round-trip v4 avec caractères français, retours de ligne, script long, groupes, polices manquantes et segments ambigus.
- Rejeter toute demande CLI aux mauvais identifiants, mauvaise révision ou lot invalide sans mutation partielle; vérifier que la sauvegarde passe une seule fois et l’annuler/rétablir dans l’interface native.
- Vérifier composition/import d’un audio SFX, calage sur segment ou événement, enveloppes gain/fondu, atténuation musique et mesures sur le mix final.
- Vérifier 6 recipes, mot à mot, texte multiligne, encadrement qui suit les mesures finales et interpolation après recherches temporelles hors ordre.
- Après split/trim/move/delete de vidéo, image ou audio, contrôler l’actualisation ou le diagnostic des ancrages et timings.
- Capturer l’interface finale à 1920 × 1032 dock fermé et dock ouvert, puis 980 × 680, comparer aux maquettes et essayer clavier/focus, panneaux, texte long, empty/loading/error, sélection passage/mot, reprise de projet et annulation.
- Exécuter un cas CLI vers le rendu à l’écran et l’export : au moins trois passages, groupes de mots, un mot animé, cadre attaché, voix, musique atténuée et SFX synchronisé; modifier un passage puis reprendre après relance à partir de la révision persistée.
