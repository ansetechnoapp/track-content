# Export natif de 1-ready — résolution du 10 au 11 septembre 2026

## Contexte

L’utilisateur demande le MP4 contenant tout le montage `1-ready`, sans budget, et refuse un montage de remplacement ou un simple transfert SRT. CapCut Desktop installé : 9.5.0.4035. Le service web seul ne disposait pas d’un moteur CapCut initialisé.

## Symptôme et cause confirmée

L’export natif affichait d’abord les légendes automatiques comme fonctionnalités Pro. Une fois ce blocage levé sur une copie, CapCut a affiché un deuxième blocage : le modèle de texte animé LUCK (`7567623195872759093`). La liste initiale n’était donc pas un inventaire exhaustif des blocages. Les petits écarts d’arrondi de la timeline n’étaient pas la cause du refus natif.

## Résolution appliquée

Une sauvegarde intégrale et une copie avec un nouvel identifiant ont été créées avant modification. L’original est `136166FB-5F03-4ae6-BC52-56A12A9EAFE7`. La copie est `19387F50-FC56-4318-894A-AC07814E3BC5`, sans liaison Studio ajoutée.

Les quatre miroirs JSON de la copie ont reçu ces changements contrôlés :

- `materials.texts[].recognize_task_id` vidé pour les 23 légendes : ce premier changement seul était insuffisant.
- `materials.texts[].type` passé de `subtitle` à `text` pour ces 23 objets : le blocage des légendes disparaît.
- `materials.text_templates[0].resource_id` et `effect_id` vidés pour LUCK : les réglages d’export natif deviennent accessibles.

Les identifiants internes, contenus des textes, styles, polices, chemins de ressources, effets, animation, pistes et minutages sont conservés. Aucun binaire CapCut n’a été modifié. Le projet source n’a pas été modifié. Après normalisation de ces seules métadonnées, une comparaison profonde de la copie entière correspond à la sauvegarde initiale.

CapCut a produit `C:/Users/kevin/AppData/Local/CapCut/Videos/1-ready.mp4` le 10 septembre à 23:50, heure locale. Le fichier a été copié dans le dossier des exports du service et inscrit comme résultat natif vérifié.

Scripts de l’intervention : `tools/capcut-export-diagnostic.mjs` et `tools/capcut-export-ui.ps1`. Le manifeste, les sauvegardes avant chaque étape et les preuves de l’intervention sont dans `work/capcut-export-diagnostic/`.

## Validation

- MP4 H.264, 1080×1920, 30 fps, 1 948 images, durée vidéo 64,933333 s, AAC stéréo 44,1 kHz.
- Taille exacte : 99 119 656 octets.
- Décodage vidéo et audio intégral avec FFmpeg : code 0, aucun message d’erreur.
- Les données des 17 segments vidéo, 23 légendes, du modèle LUCK et de l’audio sont conservées. Aperçu LUCK observé avant/après le dernier patch à `00:00:04:19` ; images du MP4 contrôlées, incluant l’animation et la fin.
- SHA-256 de l’original resté inchangé : `280215191a88201e1ca117a171fd39a22180e51060cbf0e5d6cf5d8284f25c63`.
- SHA-256 du MP4 : `d551656ff0502b8e76473eb93bb8d45f97a9b88d12b7db3d1f2a3ba820d55eba`.
- Export enregistré : `capcut-export-4ed77dc9-eee9-4d77-8ef2-543890706523`.
- API latest : résultat `completed` ; endpoint fichier : HTTP 200, `video/mp4`, longueur exacte.
- Lecteur et lien « Télécharger le MP4 vérifié » visibles dans l’interface. L’écran distingue maintenant un fichier terminé du diagnostic pour un nouveau rendu.
- Lecteur web : `readyState=4`, durée 64,946009 s, 1080×1920, aucune erreur média. Lint ciblé passé et 9 tests du contrat d’export passés.

## Prévention et limites

Toujours sauvegarder le projet et modifier exclusivement une copie fermée dans CapCut. Vérifier tous les miroirs et conserver une preuve des différences exactes. Ne jamais déclarer qu’un rendu est produit à partir de la seule disparition d’un blocage : contrôler le fichier natif et son décodage.

Cette résolution est vérifiée pour ce projet et cette version. Elle n’installe pas un moteur générique d’export dans le service web. L’interface fournit le MP4 déjà produit ; le lancement automatique de nouveaux rendus reste distinct. Aucune égalité pixel par pixel sur l’intégralité des images avec un export original n’a été mesurée, puisque cet export original était bloqué. Les mises en forme du projet ont été conservées, sans correction éditoriale des textes débordant du cadre.

## Ce que l’automatisation doit apprendre de cet essai

Le pré-contrôle doit distinguer quatre classes au lieu de renvoyer une seule liste « bloqué » :

1. **Métadonnées de catalogue** : références de reconnaissance automatique (`recognize_task_id`, `type=subtitle`) et références de modèle (`text_templates[].resource_id/effect_id`). Elles peuvent être détachées dans une copie si le contenu rendu reste présent dans les objets texte, les pistes et les ressources locales. La copie doit être rechargée dans CapCut et testée ; il ne faut jamais conclure à partir du JSON seul.
2. **Réparations numériques sûres** : bornes de source dépassant de quelques millisecondes, départs négatifs sub-image, arrondis de frames et chevauchements inférieurs à une image. Pour `1-ready`, le dernier plan du fichier HEVC `snaptik_7540980202600500494_v3.mp4` dépasse sa durée décodable d’environ 16 ms ; la narration MP3 dépasse sa durée réelle d’environ 24 ms ; deux raccords sont au voisinage de 15,1 s et 29,9 s. Ces ajustements doivent être bornés par la cadence et journalisés.
3. **Complexité des médias** : 17 occurrences vidéo pour 7 fichiers physiques, doublons d’UUID conservés, sources H.264 24/30 fps et HEVC 60 fps, dimensions 576×1024, 720×1280 et 1080×1920, pistes audio intégrées souvent réduites à zéro, plus une narration séparée. Le mapping doit rester par occurrence et respecter volume, vitesse, crop, miroir et ordre des pistes ; dédupliquer les UUID ferait perdre le montage.
4. **Environnement et disponibilité** : le moteur web n’est pas le moteur CapCut. CapCut Desktop doit être fermé pendant la copie, lancé ensuite, attendre le chargement complet du `draftId` de la copie, ouvrir les réglages d’export, choisir un dossier local, lancer et attendre un fichier stable. Les journaux montrent aussi des timeouts de détection GPU Intel UHD 620 et un espace local proche de 10 Go ; ce sont des conditions de reprise et de délai, pas des éléments du montage à supprimer.

## Correction du pré-contrôle après l’essai

L’audit du brouillon original a révélé un défaut indépendant de CapCut : le segment LUCK référence l’identifiant de `text_templates`, tandis que le contenu éditable « LUCK » est référencé plus loin par `text_info_resources[].text_material_id`. Le service cherchait uniquement cet identifiant dans `materials.texts`, signalait à tort « Texte 4.1 vide » et annonçait 23 textes au lieu de 24.

`tools/capcut-export-service.mjs` résout maintenant les deux formes de référence, reprend le clip de `attach_info` pour le transform du template et conserve son identifiant de template et de matériau texte dans le plan. Le blocage propriétaire reste volontairement présent : cette correction améliore le diagnostic et prépare le pont natif, elle ne prétend pas reproduire le template avec FFmpeg. Le brouillon réel retourne désormais 17 segments vidéo, 1 audio, 24 textes dont 23 légendes automatiques, sans avertissement de texte vide. Le contrat de test couvre cette régression ; lint et 9/9 tests ciblés passent.

La séquence reproductible est donc : empreinte source → copie complète avec nouveau `draftId` → audit JSON et médias → patch minimal des marqueurs de catalogue dans tous les miroirs → ouverture native de la copie → export → attente de stabilisation du fichier → FFprobe et décodage intégral → contrôle des dimensions, cadence, nombre d’images, durée, audio et empreinte source → enregistrement idempotent du résultat. Le service actuel sait auditer et servir le résultat, mais `nativeExactEngineReady()` reste volontairement faux : il manque encore un pont CapCut Desktop fiable pour automatiser les étapes d’ouverture et d’export au lieu de les exécuter par l’interface.

## Accès depuis l’interface

Ouvrir l’outil Export avec `capcutDraftId=136166FB-5F03-4ae6-BC52-56A12A9EAFE7`, résolution 1080p et qualité Standard. Le fichier se lit et se télécharge depuis la même page. La mémoire demeure accessible depuis `memory/index.md`.
