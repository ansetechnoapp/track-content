# Tests réels B-roll, téléchargement public et transcription YouTube — 12 octobre 2026

## Explication et optimisation demandées ensuite

L’utilisateur a demandé comment les acquisitions avaient été faites et quelle méthode recommander aux prochains agents pour aller vite gratuitement. Le guide propriétaire a été complété avec une décision par état des accès : réutilisation locale, API déjà connectée, parcours public immédiat, puis recherche de scène/transcription selon le besoin. La documentation officielle Pexels consultée confirme la gratuité de son API; aucune clé n’a été créée et aucun essai API connecté n’a été ajouté pendant cette explication. Les recommandations de rapidité sont qualitatives : aucune comparaison de débit entre sources n’a été mesurée.

Les recommandations détaillées restent dans memory/agents/10-recherche-medias-broll.md : candidats limités, résolution choisie selon la sortie, sélection regroupée dans un manifeste, réutilisation des relevés existants et contrôles après transformation. Aucun cache automatique nouveau n’est annoncé pour le helper de revue existant.

## Demande et correction de méthode

L’utilisateur demandait des fichiers réellement récupérés et visibles, puis une structure réutilisable. Les premiers précontrôles Sites, décrits dans [le rapport initial](broll-preflight-and-capcut-registry-repair.md), n’avaient produit aucun média. Après son autorisation explicite, l’agent a utilisé Web/MCP navigateur et les liens publics observés, au lieu de transformer des prérequis API absents en blocage général.

Budget dépensé : zéro. Aucun compte créé, clé générée, plugin installé, achat, carte ou écriture de timeline CapCut.

## Résultats persistants

Dossier de test : work/media-research-tests/2026-10-12. Ce sont des tests de système; aucun nouveau projet de production ou brouillon CapCut n’a été créé.

| Cas | Fichier réel | Contrôle |
|---|---|---|
| Pexels vidéo, Vanessa Garcia | pexels-randonneurs-6318894.mp4 | 21 010 009 octets; 2160×3840; 7,8 s; 25 i/s |
| Pexels photo, Tatiana Abramova | pexels-foret-12019099.jpg | 3 243 098 octets; 3024×4032 |
| Pixabay vidéo, JoshuaWoroniecki | pixabay-foret-203449.mp4 | 48 649 908 octets; 3840×2160; 15,565 s; 59,94 i/s |
| Pixabay photo, Juncala | pixabay-foret-7406241.jpg | 431 919 octets; 1280×853; variante publique affichée, pas l’original complet |
| Mixkit vidéo | mixkit-randonneurs-43151.mp4 | 5 479 519 octets; 1280×720; 15,306958 s; 23,976 i/s |
| Clip.Cafe, Hobbit | clipcafe-hobbit-reference.mp4 | 843 406 octets; 1920×1080; 5,635667 s; 23,976 i/s; référence personnelle |
| YouTube/Sintel → fichier officiel Blender | sintel-quete-02m14s750.mp4 | 435 944 octets; coupe demandée 134750→137850 ms; fin encodée 137875 ms; 960×410; 3,125 s / 75 images à 24 i/s |

Les URL, dates, SHA-256, créateurs et routes réelles sont enregistrés dans research.json et review/report.json. Les aperçus ont été regardés : deux randonneurs Pexels en forêt dense, forêt Pixabay avec soleil, couple Mixkit en marche et scène de fuite du Hobbit. L’orientation verticale Pexels et l’obscurité du plan Mixkit sont des choix de cadrage/lumière à prendre en compte.

Sources sélectionnées :

- [Pexels vidéo](https://www.pexels.com/video/a-man-and-woman-walking-at-the-forest-6318894/) et [photo](https://www.pexels.com/photo/trees-in-the-forest-12019099/).
- [Pixabay vidéo](https://pixabay.com/videos/forest-trees-sunlight-old-forest-203449/) et [photo](https://pixabay.com/photos/forest-fog-coniferous-forest-7406241/).
- [Mixkit vidéo](https://mixkit.co/free-stock-video/couple-exploring-a-forest-43151/), indiquée sous licence Free.
- [Clip.Cafe scène](https://clip.cafe/the-hobbit-an-unexpected-journey-2012/thorin-go-go-go/).
- [YouTube officiel Blender](https://www.youtube.com/watch?v=eRsGyueVLvQ), [distribution auteur](https://durian.blender.org/download/) et [conditions/crédits CC BY 3.0](https://durian.blender.org/about/).

Les restrictions Pexels/Pixabay/Mixkit restent à vérifier pour le montage choisi. Clip.Cafe ne devient pas libre de droits : usage reference_only. Le test local Sintel n’est pas une publication; conserver les crédits demandés avant une utilisation publiée.

## Transcription et coupe réellement exécutées

L’onglet YouTube affichait Sintel, la chaîne vérifiée Blender @BlenderOfficial et la durée 14:48. La méthode documentée content.exportYouTubeTranscript du navigateur MCP a retourné un fichier TXT, copié dans youtube-sintel-transcript.txt. Il contient des débuts de segments en français, arrondis à la seconde. Aucun MCP YouTube fournisseur distinct n’était installé.

Les fichiers sintel_en.srt et sintel_fr.srt ont été récupérés auprès de durian.blender.org. Ils fournissent des bornes exactes, et non seulement des débuts. Pour la réplique à 135000→137500 ms, l’extraction FFmpeg depuis le MKV officiel a produit un MP4 avec les marges 250 ms avant et 350 ms après. Le master entier n’a pas été enregistré. Le texte YouTube français diffère légèrement du SRT auteur : ne pas les assimiler sans comparaison.

Clip.Cafe a livré trois segments SRT. La page indique 01:55:55 dans le film complet, non confirmé pour une édition précise. Le SRT téléchargé est décalé de +500 ms par rapport aux trois timecodes affichés dans la page. Aucune correction audio n’a été prétendue : l’alignement auditif et la qualité des raccords restent à revoir avant montage.

## Erreurs rencontrées et corrigées

1. Pexels/Pixabay HTML via fetch : 403. Le navigateur contrôlé lit les pages; les CDN publics sélectionnés téléchargent les fichiers. Pas de contournement de CAPTCHA.
2. Browser navigation YouTube : délai initial dépassé. L’onglet existait ensuite avec la bonne page; récupération de cet onglet et export de transcript réussis.
3. Clique numérique navigateur Pixabay : erreur shadow root. Relecture DOM et locator exact sur un lien observé; recherche réussie.
4. Import d’un helper local depuis Node REPL : process non défini. Exécution des helpers dans le runtime Node normal, avec arguments structurés.
5. ffmpeg-static : chemin renvoyé mais fichier absent. Utilisation du runtime FFmpeg/FFprobe livré dans native/track-content-desktop/runtime.
6. libx264 : encodeur absent dans ce runtime. Inspection des encodeurs et extraction réussie avec libopenh264.
7. Paramètre de registre initial de type boolean : le registre passe des valeurs texte après les flags. Remplacé par le choix explicite mode=review/acquire.
8. Acquisition du nouvel outil : photo Pexels réellement téléchargée, reçue et inspectée dans acquisition-helper/photo-test.jpg; ensuite test photo Pixabay dans le manifeste complet. Les fichiers existants ne sont pas retéléchargés.

## Structure intégrée

- AGENTS.md et l’index des thèmes pointent sur le guide média propriétaire.
- memory/agents/10-recherche-medias-broll.md décrit les parcours, l’autorisation, la matrice factuelle, les bases temporelles, les droits et les commandes.
- Les consignes vidéo et tools/video-production/README.md ont été alignées; les interdictions générales de navigateur/transcript ont été corrigées pour ce système autorisé.
- tools/media-research-core.mjs : validation, acquisition publique limitée, hash, SRT et plans de coupe.
- tools/media-research-review.mjs : inspection, aperçus, rapport et galerie.
- tools/media-research-gallery.mjs : lecteur local, provenance, téléchargement et Range; lecture seule/loopback, sous ordonnanceur.
- tools/video-production/media-acquisition-manifest.example.json : exemple réellement téléchargeable.
- package.json et tools/agent-script-registry.mjs : commandes video:media-research/video:media-gallery, identifiants video.media-research-review/video.media-research-gallery.

## Limites factuelles

Au moment des acquisitions publiques initiales, aucune clé Sites Pexels/Pixabay n’était configurée et les routes API n’avaient donc pas encore été testées. Mise à jour du 12 octobre, après enregistrement de la clé Pixabay : précontrôle `ready`, recherche vidéo de 12 résultats et téléchargement réel du résultat 1028 réussis. Aucun appel Pexels connecté n’a été mesuré. Coverr/Openverse n’ont pas été connectés; Plugin Management a trouvé vidIQ, non installé. Les acquisitions antérieures gardent leur provenance réelle et ne sont pas réattribuées à l’API.

La galerie reste disponible tant que le processus local tourne; les fichiers, rapports et documents persistent. Les scripts produisent une préparation technique et n’insèrent rien dans CapCut. Les validations de publication, des droits pour le montage précis et de qualité audio/visuelle restent celles de la production concernée.


## Validation finale exécutée

Le helper verify-flow.mjs a décodé intégralement les sept médias : sept codes 0, aucun diagnostic de décodage. Les contrats des deux commandes du registre, le confinement des chemins, le refus d’un hôte étranger, le statut Clip.Cafe et la quantification à 24 i/s ont passé leurs assertions. La galerie a répondu HTTP 200 (page/rapport), 206 pour une plage de 1024 octets, 416 pour une plage invalide, 404 pour un fichier hors liste et 405 pour une écriture POST. Les quatre modules modifiés ont passé node --check et git diff --check ne signale aucun défaut. Dans le navigateur réel, les cinq vidéos ont atteint readyState 4 avec error=null et les bonnes durées. Détails persistants : work/media-research-tests/2026-10-12/verification.json.

Le téléchargement depuis le lien de la galerie a aussi été exécuté par le navigateur MCP : Downloads/sintel-quete-02m14s750.mp4, 435944 octets, SHA-256 identique au fichier contrôlé. La galerie a été relue dans le navigateur avec ses sept cartes, ses sources, ses licences, ses SRT et les bornes de coupe lisibles. Le processus de galerie démarré pour cette livraison porte le PID 25760, port loopback 3777; aucun autre service n’a été arrêté pour l’ouvrir.

## Configuration des futurs agents — vérification du 12 octobre 2026

Les pages officielles Pexels et Pixabay ont été consultées pour préparer les accès. À cette date, Pexels indique suspendre l’émission de nouvelles clés API; les téléchargements publics Pexels testés restent disponibles sans cette clé. Pixabay expose sa clé sur la page API après connexion. Son contrat demande de mettre les résultats en cache 24 h et limite normalement le débit à 100 requêtes par minute.

Pour éviter que les agents répètent la même recherche Pixabay depuis l’interface ou la CLI, `sites.rs` réutilise maintenant toute recherche terminée identique pendant 24 h, dans le même projet et le même fournisseur/type/requête/page/nombre de résultats. La réponse annonce `cache_hit` et l’identifiant source pour les téléchargements. Le formulaire masqué **Sites et médias** enregistre les clés prises en charge dans le Gestionnaire d’informations d’identification Windows; aucune clé ne doit aller dans un fichier `.env` ou dans le dépôt. L’API YouTube de téléchargement de sous-titres requiert un compte autorisé à modifier la vidéo; les essais publics continuent donc d’utiliser l’export du navigateur MCP.

La documentation Pexels actuelle expose la recherche vidéo versionnée `/v1/videos/search`; le chemin du module Desktop a été mis à jour à cette forme. Les pages directes et l’instruction utilisateur minimale sont dans [le guide propriétaire des médias](../agents/10-recherche-medias-broll.md). Le statut de Pexels est daté et doit être revérifié par un futur agent avant de demander une clé.

Validation précédente du cache : `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop sites::tests::completed_pixabay_searches_are_reused_for_24_hours_by_exact_request_scope -- --exact --test-threads=1` — 1 test réussi. Il couvre le hit exact, la requête différente, l’isolation du projet et l’expiration après 24 h.

## Mise en service Desktop — validation finale du 12 octobre 2026

Un second défaut bloquait les précontrôles avant même l’appel fournisseur : Sites vérifiait l’identifiant du projet uniquement dans l’ancienne table native `projects`, alors que les projets de production actifs sont aussi tenus dans `project_registry`. Le projet canonique `projet-3f424433-6d23-4ac7-8b78-56d34be295d7` était actif et vérifié dans le registre mais absent de la table historique. Le précontrôle le déclarait donc à tort inconnu.

`sites.rs` accepte désormais un projet actif trouvé dans l’une ou l’autre table, et refuse toujours les projets archivés ou inconnus. Après recompilation, les précontrôles Pexels et Pixabay issus des demandes enregistrées confirment tous deux `project_exists: true`; leur seul blocage est la clé API fournisseur absente. La route vidéo Pexels a également été alignée sur `/v1/videos/search`. Aucun appel API n’a été émis sans clé.

Validation reproductible : suite ciblée `sites::tests` — **19 réussis, 0 échec, 303 filtrés**; build du binaire Desktop debug — **réussi**; `rustfmt --check --edition 2024` et `git diff --check` — **réussis**. Le catalogue CLI, le runtime Sites/CEF et les deux précontrôles démarrent correctement. Cargo conserve trois avertissements préexistants de variables inutilisées dans `src/terminal.rs`.

Au moment où ce correctif UI a été livré, la clé Pixabay n’était pas encore enregistrée; l’étape restante était que l’utilisateur l’obtienne [sur la page officielle Pixabay API](https://pixabay.com/api/docs/) et la saisisse lui-même dans **Sites et médias → Pixabay → clé API → Enregistrer**, sans la communiquer à l’agent. Cette étape est désormais terminée; la vérification du précontrôle, la recherche et le téléchargement réels sont consignés dans la section ajoutée à la fin de ce rapport.

Pour Pexels, la page d’aide officielle signalait le 12 octobre 2026 que l’émission de nouvelles clés était suspendue ([aide sur les clés](https://help.pexels.com/hc/en-us/articles/900004904026-How-do-I-get-an-API-key)); ne pas faire perdre de temps à créer une clé indisponible. Si une clé existe déjà, le même écran peut l’enregistrer et la prévalidation est prête.

## Accès utilisateur à Sites — vérification du shell le 12 octobre 2026

À la question « où cliquer pour ouvrir Sites et médias », la vérification du code a confirmé qu’aucune destination cliquable n’est présente dans le rail, les menus Fichier/Affichage ou le sélecteur d’espace. La référence UI antérieure indiquait déjà que l’entrée avait été retirée du rail, mais le guide B-roll demandait encore à l’utilisateur d’ouvrir cet écran sans expliquer cette limite; il a été corrigé.

L’application Desktop tournait dans `target/debug`, mais la surface native n’était pas exposée par l’inspection visuelle CUA (`apps: []`), donc aucune capture actuelle de la fenêtre n’a pu être obtenue. L’essai CLI `sites open pixabay` a renvoyé `waiting_for_desktop`; cette commande dépose une demande et ne suffit pas à prouver que la fenêtre a navigué. Dans le code, `take_open_request` est appelé par le workspace Sites lui-même, ce qui ne fournit pas d’entrée quand l’utilisateur est sur un autre écran. Aucune modification UI n’a été faite : la procédure native exige une capture du build courant et une maquette pré-code avant d’éditer la navigation. Le parcours clé API de Sites reste inaccessible à l’utilisateur tant qu’un point d’entrée visible n’est pas ajouté et validé.

## Correction ultérieure de l’accès GUI — 12 octobre 2026

L’utilisateur a fourni une capture actuelle et indiqué la position attendue par une flèche verte : sous Paramètres, dans le rail gauche. `NAVIGATION_RAIL_ORDER` place maintenant `Screen::Sites` après Paramètres et un séparateur; `primary_section_label(Screen::Sites)` affiche `Atelier natif`, tandis que le titre d’onglet reste `Sites et médias`. Le clic emprunte le routage existant de destination du rail.

Vérifications : les deux tests de contrat du rail/libellé passent; le build `--release --features gui-diagnostics` réussit; les captures post-build du profil temporaire à 1920 × 1058 et 980 × 680 ont été relues. Elles montrent Sites sélectionné sous Paramètres et `Atelier natif` dans le sélecteur. Le profil est vide, le WebView2 n’est pas initialisé et aucun clic interactif n’a été exécuté. Voir [la maquette, les captures et le manifeste](../../design/native-desktop-mockups/sites-rail-entry-2026-10-12/README.md). Le processus Desktop `target/debug` déjà ouvert reste l’ancien binaire; le build de revue est `target/release` avec `gui-diagnostics`, pas un paquet installé.

## Vérification réelle de la clé Pixabay et du téléchargement — 12 octobre 2026

Le précontrôle sûr du projet canonique renvoie `ready`; il confirme la présence d’un identifiant dans le Gestionnaire d’informations d’identification Windows sans révéler la clé. La recherche API `pixabay-broll-smoke-retry-20261012` a obtenu 12 vidéos sur « person thinking starting work at desk ». Le résultat Pixabay 1028 de Coverr-Free-Footage, intitulé sur sa page « Homework, girl, student », a été téléchargé par la tâche `pixabay-broll-download-1028-retry-20261012`.

La tâche est `completed`. Le reçu persistant contient le chemin original, `site_artifacts[].storage_ref`, la provenance `https://pixabay.com/videos/id-1028/`, 3 821 770 octets et SHA-256 `ae448005457810cb6c635e4bc52148fe6ba5a5de33ffcd848aa1a24b56c66beb`. La copie de test [`pixabay-broll-1028.mp4`](../../work/media-research-tests/2026-10-12/pixabay-broll-1028.mp4) a la même taille et empreinte. FFprobe confirme MP4/H.264, 1920 × 1080, 25 i/s et 11,52 s; l’affiche de contrôle et le reçu JSON sont conservés à côté. La réussite porte sur l’API vidéo Pixabay; elle ne certifie pas la licence pour un montage précis.

Deux défauts réels ont été réparés avant que le téléchargement aboutisse : le stockage des tâches échouait sur la clé étrangère d’un projet canonique absent de l’ancienne table native, et deux tampons locaux de 1 Mio provoquaient un débordement de pile du worker. Les reçus de ces projets sont maintenant écrits dans la tâche Sites sans ligne de projet fictive, et les tampons sont alloués sur le tas. Le test ciblé de persistance, les 19 tests Sites et la reconstruction Desktop ont réussi. La première tentative de téléchargement a échoué sur ces défauts; l’essai réussi utilise une nouvelle tâche et conserve séparément l’historique des deux.

## État courant des autres sources — vérification du 12 octobre 2026

Le précontrôle réel Pexels renvoie `blocked` avec un seul blocage : clé API absente. Le projet canonique est accepté. Le catalogue dit `available_with_api_key` parce que l’adaptateur existe; il ne garantit pas que le secret est configuré. L’aide officielle Pexels indique que l’émission de nouvelles clés est suspendue au 12 octobre 2026. Le parcours public Pexels avait déjà permis de récupérer une vidéo et une photo de test.

Mixkit : une vidéo a été recherchée et téléchargée par le parcours public testé, sans API Sites. YouTube : l’export de transcription du navigateur MCP et une coupe issue du master officiel Blender ont été réalisés; il ne s’agit pas d’un MCP YouTube général. Google confirme que `captions.download` exige un compte autorisé à modifier la vidéo. Clip.Cafe : extrait et SRT récupérés uniquement comme matériel `reference_only`. Coverr et Openverse n’ont pas été testés; `Coverr-Free-Footage` était seulement le créateur d’un résultat renvoyé par Pixabay. Google Flow/Vids et Meta AI restent hors du parcours B-roll et leur catalogue Sites les signale non vérifiés.
