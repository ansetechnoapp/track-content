# Recherche de médias, B-roll et coupes timecodées

Entrée propriétaire pour les agents qui doivent illustrer une narration. Lire aussi [CapCut et médias](./03-video-capcut-medias.md). Les essais initiaux sont dans [le rapport du 12 octobre](../2026-10-12/broll-real-acquisition-and-transcripts.md); les intégrations et téléchargements Openverse/Coverr du 13 octobre sont dans [le rapport de mise à jour](../2026-10-13/openverse-coverr-acquisition.md). La [galerie unifiée des neuf médias testés et de leurs transcriptions](../../work/media-research-tests/review/gallery.html) permet de revoir tous les cas ensemble.

## Autorisation et autonomie

Le 12 octobre 2026, l’utilisateur a explicitement demandé les recherches, les téléchargements réels, les transcriptions, les tests et la correction autonome des problèmes. L’exécution actuelle, y compris le contexte de navigateur et la remise des propositions, suit [07 — collaboration dans le Studio et navigateur autorisé](./07-logiciel-de-bureau.md#collaboration-dans-le-studio-et-navigateur-autorisé). Ne pas redemander une autorisation de recherche déjà donnée ni arrêter toute la tâche parce qu’un adaptateur manque de clé. Les essais datés ci-dessous conservent le nom réel de leur ancien parcours; ils ne constituent pas une autorisation actuelle de ce parcours.

Cette autorisation concerne la recherche et la préparation de médias; elle ne constitue pas une licence accordée par un tiers. Budget zéro, aucun ajout de carte. Ne pas contourner un paiement ou un contrôle d’accès, réutiliser des cookies privés, afficher des clés ou inventer un reçu MCP/API. Les autres règles d’identité, de validation éditoriale et d’écriture CapCut conservent leur portée.

## Capacités effectivement vérifiées

| Source/parcours | Résultat réel | À retenir |
|---|---|---|
| Pexels vidéo et photo, page officielle → lien public CDN | MP4 2160×3840, 7,8 s; JPEG 3024×4032 | L’absence de clé API n’empêche pas ce parcours public. Garder auteur, page et licence. |
| Pixabay, navigateur MCP → lien public CDN | MP4 3840×2160, 15,565 s et JPEG 1280×853 | Un fetch HTML 403 ne prouve pas que le navigateur ou le téléchargement public est bloqué. |
| Mixkit, page asset → source vidéo publique | MP4 1280×720, 15,307 s | Vérifier la licence de cet asset : Free et Restricted coexistent. |
| YouTube, navigateur MCP → export de transcription | Sintel, chaîne Blender vérifiée; texte français avec débuts de segments | Export réussi via content.exportYouTubeTranscript. Ce n’est pas un fournisseur YouTube natif installé. |
| Blender, distribution de l’auteur + SRT officiels | SRT EN/FR et coupe locale de 3,1 s | Source réutilisable sous CC BY 3.0; conserver les crédits demandés et indiquer les modifications. |
| Clip.Cafe, page publique → MP4/SRT de courte référence | MP4 1080p 5,636 s et trois sous-titres | Référence personnelle; aucune licence de publication commerciale établie. |
| Pixabay API par Sites | Précontrôle `ready`; recherche vidéo authentifiée et téléchargement du résultat 1028 vérifiés le 12 octobre | La clé reste dans le Gestionnaire d’informations d’identification Windows; ce test ne couvre pas l’endpoint photo. |
| Pexels API par Sites | Précontrôle `blocked` faute de clé; photo et vidéo récupérées par le parcours public auparavant testé | Pexels public reste utilisable sans clé. Ne pas confondre route web et appel API. |
| Openverse API images → manifeste → acquisition → galerie | Recherche anonyme puis image pleine taille CC0 récupérée le 13 octobre; 1024 × 683, JPEG, 199 296 octets | Images fixes seulement. Openverse avertit que les licences/attributions de son index ne sont pas garanties : vérifier l’original. Ses conditions réservent aussi la possibilité de frais pour l’usage commercial/intensif; les relire avant ces usages. |
| Coverr, page publique → URL observée du lecteur → acquisition → galerie | Page « Ocean waves », mention `Free Commercial Rights`; MP4 H.264 1280 × 720, 27,152 s, récupéré le 13 octobre sans clé | Le site public fonctionne sans MCP. La licence de la page autorise l’usage commercial gratuit; vérifier personnes, marques et propriétés visibles. |
| Coverr MCP officiel | Endpoint documenté, clé absente et connexion non réalisée | Pages officielles API contradictoires sur les droits commerciaux. Pour du B-roll de production, préférer le parcours page publique vérifié; ne pas activer l’API sans revoir ses conditions. |
| vidIQ | Plugin trouvé dans Plugin Management, non installé | Offre annoncée de recherche/transcription YouTube; ne pas annoncer qu’un MCP vidIQ a été testé. |

Aucun serveur MCP Pexels, Pixabay, YouTube ou Clip.Cafe distinct n’a été installé pendant ces tests. Openverse est relié par le script REST local, et Coverr par une page publique et une URL de lecteur observée; aucun de ces constats ne crée un MCP connecté. Les modules Sites natifs restent les adaptateurs Pexels/Pixabay de Desktop.

## Accès à l’écran Sites — correction de navigation du 12 octobre 2026

L’écran et le formulaire **Sites et médias** sont accessibles depuis une icône dédiée tout en bas du rail gauche, sous **Paramètres** et un séparateur. L’icône utilise `Icon::Sites`, affiche l’infobulle **Sites et médias**, ouvre l’onglet `Screen::Sites` et reste sélectionnée quand cet écran est actif. L’écran n’est pas une option du sélecteur des espaces principaux; quand il est ouvert, le sélecteur affiche **Atelier natif** comme destination de retour. L’onglet **Sites et médias** reste visible dans la barre d’onglets.

La recherche Pexels/Pixabay et les tâches restent au centre. Pour naviguer sur le Web, se connecter à Flow ou sélectionner/importer des médias Flow, ouvrir **Navigateur** dans le panneau droit (bouton **+** s’il n’est pas déjà dans la barre). Le navigateur CEF garde son profil Sites unique; ne pas chercher une barre d’adresse ou une zone Web dans l’écran central.

Cette correction a été demandée après que le code précédent et la capture utilisateur ont révélé l’absence de toute entrée cliquable. Les agents doivent diriger l’utilisateur vers l’icône Sites sous Paramètres; ne plus lui demander de la chercher dans le sélecteur. Un binaire déjà ouvert, compilé avant le correctif, ne se met pas à jour à chaud : il faut lancer une version reconstruite pour voir l’icône.

La revue post-build du 12 octobre a contrôlé les captures Release `gui-diagnostics` à 1920 × 1058 et 980 × 680. L’entrée apparaît sous Paramètres et le sélecteur affiche `Atelier natif`; l’état de capture n’a pas de projet actif. Voir le [manifeste et les limites de revue](../../design/native-desktop-mockups/sites-rail-entry-2026-10-12/post-build/review.json). Le build Capture valide le rendu mais n’est pas un paquet Release installé; le clic réel n’a pas été automatisé.

`TrackContentDesktop.exe sites open pixabay` écrit toujours une demande `waiting_for_desktop`; il ne lance pas l’application et ne navigue pas depuis les autres écrans. L’utiliser seulement si l’écran Sites est déjà actif, sinon ouvrir l’écran par son icône puis continuer. Les acquisitions publiques sans clé restent disponibles; aucune clé ne va dans le dépôt ou le chat.

## Mise en service API — clé enregistrée depuis Sites et médias

Le code Sites est déjà prêt. Aucun `.env`, fichier de configuration du dépôt ou serveur MCP fournisseur ne doit recevoir une clé.

1. Pour activer la recherche API images/vidéos, ouvrir la [documentation API Pixabay](https://pixabay.com/api/docs/) après connexion à Pixabay; la clé apparaît dans cette page. La documentation confirme que l’API gratuite couvre les photos et vidéos.
2. Dans le logiciel lancé avec le correctif, cliquer l’icône Sites sous Paramètres, choisir **Pixabay**, coller la clé dans le champ masqué **clé API**, puis cliquer **Enregistrer**. Le logiciel la garde dans le Gestionnaire d’informations d’identification Windows. Ne jamais la coller dans le chat, le dépôt, un manifeste, une commande ou un journal.
3. Confirmer que l’écran indique **clé enregistrée dans Windows**; ensuite, l’agent exécute `sites preflight`, puis une seule recherche réelle ciblée. Les résultats correspondants de même projet, fournisseur, type, requête, page et nombre sont réutilisés pendant 24 h; un cache atteint ne produit pas un nouvel appel API.
4. Pexels reste utilisable par son site public sans clé. Sa [page d’aide officielle, revérifiée le 13 octobre 2026](https://help.pexels.com/hc/en-us/articles/900004904026-How-do-I-get-an-API-key), indique que l’émission de nouvelles clés est suspendue. Ne pas perdre de temps à créer un compte dans le seul but d’obtenir une nouvelle clé; si une clé existe déjà, l’enregistrer dans le même écran **Sites et médias**.

Pour les autres parcours publics, aucune configuration de clé n’est nécessaire : Mixkit se recherche depuis son site public; YouTube se consulte dans CEF intégré, avec son panneau de transcription lorsqu’il est disponible; Clip.Cafe fournit le parcours de repérage précédemment testé. L’export `content.exportYouTubeTranscript` appartient au navigateur MCP de l’essai historique et n’est pas une capacité CEF établie. L’API officielle YouTube `captions.download` n’est pas une solution générique : Google exige que le compte ait le droit de modifier la vidéo. Ne créer ni projet Google Cloud ni OAuth juste pour lire une transcription publique.

Pour une **image fixe**, lancer `pnpm run video:openverse-search --query "blue ocean waves" --license cc0,pdm --limit 8`. La recherche anonyme a fonctionné sans clé. Dans ce dépôt avec pnpm 10, passer les options directement après le nom du script : un séparateur `--` supplémentaire est transmis au programme et casse la recherche Openverse. Après avoir choisi un UUID, relancer la même commande avec `--pick <uuid> --manifest project/<folderId>/production/openverse.json`, puis `pnpm run video:media-research --manifest <manifeste> --local-project-id <folderId> --acquire`. Les binaires et leurs aperçus vont dans le hub média du projet; reçus, rapports et manifests restent textuels. Le script limite les licences par défaut à CC0/PDM, conserve auteur, page d’origine, attribution, version de licence et hash; il ne traite pas Openverse comme une banque de vidéos. Openverse indique que les licences/attributions de son index peuvent être incorrectes : ouvrir l’original et vérifier la licence avant un usage publié. Ses conditions d’API réservent la possibilité de frais pour les usages commerciaux ou intensifs; relire les [conditions officielles](https://github.com/WordPress/openverse/blob/main/documentation/terms_of_service.md) avant d’en faire un flux commercial régulier, et ne jamais laisser une tâche tourner en boucle.

Pour une **vidéo Coverr**, le parcours réellement testé est la page publique (pas le MCP) : la page d’asset affiche le badge **Free Commercial Rights**, et l’URL 720p publique du lecteur peut être enregistrée dans un manifeste `provider: "coverr"`; l’acquisition contrôlée autorise uniquement les chemins MP4 observés sur `cdn.coverr.co`. La [licence publique Coverr](https://coverr.co/license) autorise l’usage commercial gratuit et ne rend pas l’attribution obligatoire pour le téléchargement gratuit, mais les personnes, marques et propriétés visibles restent à examiner. Le [MCP Coverr](https://api.coverr.co/docs/mcp/) exige une clé. Les [anciennes conditions API](https://api.coverr.co/docs/start/) interdisent encore le commercial, alors que la page développeurs actuelle l’annonce permis : tant que ce conflit n’est pas clarifié, ne pas utiliser l’API/MCP pour un projet commercial; prendre les clips du site public et vérifier le badge/licence de chaque page.

### Configuration MCP Coverr — optionnelle, non activée

Le serveur MCP officiel utilise `https://mcp.coverr.co/mcp`; chaque appel exige une clé via `x-api-key`. Si Coverr autorise l’usage envisagé et qu’une clé est fournie, la configuration Codex locale peut être ajoutée dans `%USERPROFILE%\.codex\config.toml` :

```toml
[mcp_servers.coverr]
url = "https://mcp.coverr.co/mcp"
env_http_headers = { "x-api-key" = "COVERR_API_KEY" }
```

La valeur `COVERR_API_KEY` désigne une variable d’environnement locale; sa valeur secrète ne va ni dans ce fichier du dépôt ni dans un prompt/journal. Après sa définition, relancer Codex et vérifier `codex mcp list`. La référence officielle Codex confirme `url` et `env_http_headers` pour les serveurs HTTP. Le [portail Coverr Developers](https://coverr.co/developers) annonce une démo gratuite à 50 appels/heure, avec attribution Coverr et usage commercial permis; la [documentation API historique](https://api.coverr.co/docs/) limite toutefois le libre accès à l’usage personnel, hobby ou staging et exclut le commercial. Comme le droit applicable aux API/MCP reste contradictoire, ne pas activer ce serveur pour un montage commercial avant confirmation écrite des conditions. La licence des téléchargements du site public est différente et est documentée séparément ci-dessus. Le MCP propose également des fonctions de génération qui dépensent des crédits : ne jamais les appeler dans ce flux à budget zéro.


Cette configuration ne suppose pas qu’un MCP spécifique existe. Si Sites n’est pas ouvert ou sa session n’est pas active, initialiser sa surface selon le contrat live; les liens publics déjà observés restent exploitables par le téléchargeur du projet. L’absence éventuelle d’une clé fournisseur bloque uniquement la recherche API structurée correspondante, pas l’acquisition publique testée. La clé Pixabay du poste a déjà passé le précontrôle et une acquisition vidéo réelle.

Quand un projet est uniquement présent dans le registre canonique, les anciens catalogues généraux d’opérations/artefacts ne peuvent pas lier une ligne directement. Sites conserve alors les résultats et les reçus de médias dans le job; lire `sites task <request_id>` et utiliser `job.outputs.site_artifacts[].storage_ref` / `sha256` pour retrouver le fichier et vérifier son empreinte. Ne pas créer de ligne de projet native pour contourner cette frontière.

## Méthode recommandée pour aller vite, gratuitement

Cette priorité est un choix opérationnel fondé sur les essais du projet, pas un classement de débit mesuré entre les fournisseurs. Distinguer une recherche ponctuelle avec les accès actuels d’une série de recherches avec API déjà connectées.

| Situation | Chemin recommandé | Gain attendu |
|---|---|---|
| Un fichier déjà présent correspond au besoin | Réutiliser ce média et son relevé dans le projet | Aucun téléchargement ni nouvelle recherche; garder la variante et les repères exacts. |
| API Sites déjà connectée | Utiliser la clé valide disponible; au 13 octobre 2026, Pixabay est prêt, tandis que Pexels est bloqué faute de clé et suspend les nouvelles émissions | Résultats structurés : identifiants, dimensions, fichiers et provenance; moins de clics répétés. |
| Clé API absente, résultat demandé maintenant | Navigateur contrôlé → page précise → lien public observé → acquisition par script | Parcours déjà testé, sans installation de MCP fournisseur ni configuration préalable. |
| Illustration fixe sans clé | Script `video.openverse-image-search` avec filtres CC0/PDM → vérifier l’original → acquisition via le manifeste commun | Recherche et proxy image déjà testés; vérifier les droits, car l’API n’en garantit pas l’exactitude et les conditions réservent des frais commerciaux/intensifs. |
| Les premiers candidats ne conviennent pas | Une reformulation précise, puis fournisseur suivant : Pexels → Pixabay → Mixkit → Coverr | Éviter de consulter tous les catalogues pour chaque plan. Arrêter la recherche lorsqu’un plan répond au besoin. |
| Besoin d’une réplique ou d’une scène narrative précise | Repérage YouTube/Clip.Cafe; récupérer la transcription disponible, puis relever le passage visuel | Réserver le travail de transcription aux passages parlés; un B-roll muet se sélectionne par l’image. |

L’[API Pixabay](https://pixabay.com/api/docs/) permet les recherches d’images et de vidéos. Pixabay demande de mettre ses résultats en cache 24 h et limite par défaut les appels à 100 par minute; Sites réutilise maintenant une recherche réussie identique pendant ces 24 h. L’[API Pexels](https://www.pexels.com/api/documentation/) est gratuite selon ses conditions actuelles, mais l’émission de nouvelles clés est suspendue selon sa [page d’aide vérifiée le 13 octobre 2026](https://help.pexels.com/hc/en-us/articles/900004904026-How-do-I-get-an-API-key). Les acquisitions initiales du rapport ont eu lieu avant l’enregistrement de la clé Pixabay; elles ne mesuraient donc aucun appel API authentifié. La configuration a depuis été vérifiée par une recherche et un téléchargement API réels (voir ci-dessous). Ajouter un MCP tiers n’ajoute pas à lui seul une connexion ni un gain de vitesse.

### Vérification API réelle Pixabay — 12 octobre 2026

La clé Pixabay est enregistrée dans le Gestionnaire d’informations d’identification Windows. Le précontrôle Sites a renvoyé `ready`; la valeur secrète n’a été ni lue ni affichée. Refaire ce précontrôle avant chaque session d’acquisition, car une clé enregistrée peut être révoquée. Une recherche vidéo ciblée (`person thinking starting work at desk`) a renvoyé 12 candidats. Le résultat 1028, créateur Coverr-Free-Footage, est une scène d’étude au bureau ([page Pixabay](https://pixabay.com/videos/homework-girl-student-laptop-study-1028/)). `media.download` a ensuite terminé avec `best_available`. Le MP4 vérifié fait 3 821 770 octets, H.264, 1920 × 1080, 25 i/s et 11,52 s; sa SHA-256 est `ae448005457810cb6c635e4bc52148fe6ba5a5de33ffcd848aa1a24b56c66beb`.

Reçu reproductible : recherche `pixabay-broll-smoke-retry-20261012`, téléchargement `pixabay-broll-download-1028-retry-20261012`; relever le résultat avec `sites task <request_id>` et lire `job.outputs.site_artifacts[].storage_ref`/`sha256`. Une copie de revue, son affiche et les métadonnées contrôlées sont dans [`work/media-research-tests/2026-10-12`](../../work/media-research-tests/2026-10-12/). La réussite valide la clé et le trajet Pixabay **vidéo**; elle ne prouve pas la connexion d’un autre fournisseur ni la vérification juridique d’un plan pour un montage donné. Contrôler la licence et l’attribution demandée avant publication.

### État des autres sources — confirmé au 13 octobre 2026

| Source | État confirmé | Usage à recommander |
|---|---|---|
| Pixabay | Précontrôle Sites réactualisé le 13 octobre : `ready`, aucun bloqueur. La recherche et le téléchargement API d’une vidéo ont réussi le 12 octobre; l’endpoint API photo authentifié n’a pas encore été éprouvé. | Pour les vidéos, utiliser l’API Sites, puis inspecter la licence et les droits du résultat. Pour une image, l’API anonyme Openverse est déjà testée; ne pas supposer que le test vidéo valide l’endpoint Pixabay photo. |
| Pexels | Précontrôle Sites réactualisé le 13 octobre : `blocked`, clé API absente; le projet est reconnu. Une acquisition publique Pexels a réussi sans API. La page d’aide officielle, vérifiée le 13 octobre, indique que l’émission de nouvelles clés est suspendue. | Utiliser le parcours public déjà testé; ne pas demander à l’utilisateur de perdre du temps à obtenir une nouvelle clé. Si une ancienne clé existe, elle peut être enregistrée dans Sites puis précontrôlée. |
| Mixkit | Recherche publique et téléchargement d’une vidéo ont réussi; aucun adaptateur API Sites/MCP n’est configuré. | Utiliser le site public et contrôler la licence spécifique du clip. |
| YouTube | Export d’une transcription par le navigateur MCP et récupération d’un passage officiel Blender ont été testés. L’API officielle `captions.download` exige le droit de modifier la vidéo. Le plugin vidIQ est disponible mais non connecté à la vérification du 13 octobre; il n’est donc pas configuré pour les futurs appels. | S’en servir pour repérer des propos ou des scènes; ne pas assimiler transcription/téléchargement à un droit de réutilisation. Pour un MCP dédié, il faut connecter vidIQ dans l’application; sinon suivre la procédure navigateur/transcription documentée. |
| Clip.Cafe | Repérage, extrait et SRT ont été récupérés; le cas du Hobbit est marqué `reference_only`. | Repérage narratif uniquement, pas de B-roll réutilisable sans droits obtenus séparément. |
| Openverse | Recherche d’images API anonyme et acquisition réelle vérifiées le 13 octobre; pas de MCP dédié installé. L’index ne garantit pas ses données de licence. | Utiliser le script sans clé pour les images; vérifier la page originale et les droits, relire les conditions pour tout usage commercial ou intensif. |
| Coverr | Une vidéo du site public a été téléchargée et contrôlée le 13 octobre; aucun MCP connecté. Les conditions API/MCP officielles divergent encore sur l’usage commercial. | Pour une vidéo publiable, utiliser le parcours du site public et vérifier la licence de la page; ne pas appeler l’API/MCP Coverr pour un usage commercial tant que le conflit n’est pas clarifié. |

Le catalogue Sites affiche `available_with_api_key` quand l’adaptateur Pexels/Pixabay est implémenté; ce statut seul ne valide pas la clé enregistrée. Toujours exécuter `sites preflight` : le 13 octobre, Pixabay était `ready` et Pexels `blocked` pour clé absente. Meta AI, Google Flow et Google Vids ne sont pas des banques de B-roll dans ce flux; leurs adaptations de génération/export sont signalées non vérifiées.

### Repérage direct dans le navigateur intégré — 15 octobre 2026

La session CEF persistante **Recherche B-roll** a été créée séparément du profil personnel avant de parcourir les pages publiques. Les recherches ci-dessous ont été observées dans le navigateur Track Content. Openverse affiche actuellement un écran anti-bot intitulé « Un instant… »; la vérification attend l’intervention de l’utilisateur dans cette fenêtre. Aucun défi n’a été automatisé ou contourné. Les essais de cette session n’ont pas téléchargé de nouveau média.

| Site et route observée | Filtres et indices utiles | Règle de sélection |
|---|---|---|
| [Pexels vidéo](https://www.pexels.com/search/videos/?q=forest%20sunrise%20wide%20shot) — `/search/videos/?q=<requête>` | La page de recherche montrait environ 10 000 vidéos et 28 aperçus vidéo. Filtres visibles : orientation, personnes, durée, cadence 24/25/30/50/60+, 1080p/4K/8K et date. Le clic sur 4K confirme `resolution_name=4K`; orientation paysage confirme `orientation=landscape`. Les deux filtres sont automatisés par le helper. | Ignorer les promotions Canva. La recherche est consultable; une page d’asset peut encore déclencher une vérification Cloudflare, comme dans un essai précédent. Examiner la fiche dans CEF avant de décider si l’acquisition publique est possible. |
| [Pixabay vidéo](https://pixabay.com/videos/search/forest%20sunrise%20wide%20shot/?resolution_4k=1) — `/videos/search/<requête>/` | La page 4K annonçait plus de 14 000 résultats. Filtres visibles : orientation, effets (animation, ralenti, time-lapse), résolution, date, type de contenu et tri par pertinence; les cartes exposent durée, auteur et popularité. Le filtre 4K confirme `resolution_4k=1` et est automatisé par le helper. | Écarter les promotions iStock et Canva, qui ne sont pas des médias gratuits Pixabay. Les liens de fiche vidéo sont visibles sur les résultats; valider la licence et les détails du fichier avant acquisition. |
| [Mixkit vidéo](https://mixkit.co/free-stock-video/discover/forest-sunrise-wide-shot/) — le formulaire produit `/free-stock-video/discover/<slug>/` | La route directe `/search/?s=` renvoie une 404; utiliser la route `discover` construite depuis la recherche textuelle. Le test affichait deux résultats gratuits. La fiche examinée proposait la Mixkit Stock Video Free License, une durée de 26 s, 30 i/s, 1280×720 en aperçu et 1920×1080 au téléchargement. Les filtres du site n’ont pas encore été cartographiés. | Écarter les carrousels Envato et contrôler la licence indiquée sur chaque fiche; ne pas déduire les droits d’un résultat voisin. |
| [Coverr vidéo](https://coverr.co/s?q=forest%20sunrise%20wide%20shot) — `/s?q=<requête>` | La recherche annonçait 97 résultats; tri par pertinence et contrôle « Show AI-generated ». Les résultats peuvent inclure des cartes Coverr+, des vidéos IA et des annonces Shutterstock. La fiche examinée indiquait « Free Commercial Rights », 1920×1080, 13,50 Mo, H.264/5 Mb/s, 23,4 s, 60 i/s et 16:9; l’aperçu du lecteur était en 720p. | Séparer les contenus gratuits des cartes Coverr+ et des annonces; noter si un résultat est généré par IA. La [licence publique](https://coverr.co/license) reste à vérifier sur la fiche et pour les personnes, marques et propriétés visibles. |
| [Openverse images](https://openverse.org/search/image?q=forest%20sunrise%20wide%20shot) — `/search/image?q=` | La page a affiché « Un instant… » dans CEF avant de présenter des résultats; les filtres du site n’ont donc pas été vérifiés dans cette session. | En attente de résolution manuelle du défi dans le navigateur intégré. L’API image et le manifeste d’acquisition testés auparavant restent des parcours distincts; vérifier la licence et l’original comme documenté plus haut. Openverse sert aux images fixes, pas aux vidéos. |

`agent-control.mjs broll-search` ouvre ces routes dans le profil CEF **Recherche B-roll** par son identifiant exact, puis confirme l’état de la page : chargée, défi anti-bot, connexion, 404 ou résultat non confirmé. `--window-session-id` sélectionne la fenêtre Desktop; `--browser-profile` permet de préciser le profil. Si le profil manque, la commande s’arrête sans utiliser **Personnel**. `--orientation` est vérifié sur Pexels; `--resolution 4k` l’est sur Pexels et Pixabay. Régler les autres filtres dans l’interface. `broll-results` lit jusqu’à 50 cartes déjà chargées sur Pexels, Pixabay, Mixkit et Coverr et renvoie titre, lien, vignette, aperçu et texte visible, avec des indicateurs de contenus sponsorisés, premium et IA lorsqu’ils sont repérables dans la carte. Cette lecture accélère le tri initial; elle ne valide pas la licence, ne visite pas les fiches et ne télécharge pas de fichier.

~~~powershell
node $Control --window-session-id <desktop-session-id> --orientation horizontal broll-search pexels "forest sunrise wide shot"
node $Control --window-session-id <desktop-session-id> --resolution 4k broll-search pexels "forest sunrise wide shot"
node $Control --window-session-id <desktop-session-id> --resolution 4k broll-search pixabay "forest sunrise wide shot"
node $Control targets chrome_sites
node $Control --limit 20 broll-results pixabay <target_id>
~~~

Le contrôle CDP a révélé un écart entre l’identité du profil CEF et son chemin de cache dans le runtime. Le runtime résout maintenant la session par identité ou par chemin uniquement lorsqu’il n’y a pas d’ambiguïté; il ne devine pas de profil. Une reconstruction finale et une confirmation en direct restent à effectuer après la résolution du défi Openverse afin de ne pas interrompre la fenêtre. Résultats observés le 15 octobre 2026; cette première cartographie ne constitue pas encore une maîtrise exhaustive. Refaire les vérifications visuelles si un site change ses filtres, ses routes ou ses conditions.

### Réduire le travail par plan

1. Écrire le besoin sous la forme **action + sujet + cadrage + ambiance + orientation**. Exemple : « deux randonneurs marchent en forêt, plan large, lumière du matin, vertical »; essayer une formulation anglaise si utile.
2. Faire une première recherche ciblée. Examiner **3 à 5 candidats**, retenir **un principal** et éventuellement **une alternative**. Ce sont des objectifs de méthode, pas des limites imposées aux besoins du montage.
3. Regarder une prévisualisation légère avant de télécharger. Choisir ensuite la définition utile à la sortie et au recadrage : ne pas télécharger automatiquement du 4K pour chaque plan. Une variante d’aperçu reste identifiée comme telle.
4. Relever le lien choisi une seule fois. Le script d’acquisition prend en charge le transfert et le reçu; éviter de recommencer les clics de téléchargement pour chaque contrôle.
5. Conserver dans le dossier du projet le fichier, le fournisseur/identifiant/variante, son empreinte, les repères utiles et les aperçus. Réutiliser les contrôles déjà consignés lorsque le fichier est inchangé; recalculer l’empreinte en cas de doute et refaire les contrôles concernés après conversion ou coupe. Le helper de revue actuel régénère ses aperçus lorsqu’on le relance : ne pas le présenter comme un cache automatique.
6. Préparer la sélection de plusieurs plans dans un même manifeste, puis lancer une revue et une galerie communes. Ne pas lancer une galerie et un contrôle complet séparés pour chaque média.
7. Pour une vidéo parlée, rechercher une expression dans les sous-titres, revoir quelques secondes avant/après et conserver les bornes au rythme des images. Extraire seulement le passage nécessaire lorsque la source permet la lecture par plages; vérifier le résultat réel, car toutes les sources ne permettent pas ce type d’accès.

Si une route échoue, conserver la cause et changer uniquement cette route : fetch HTML 403 → CEF intégré; API sans clé → parcours public observé; export de transcription absent → sous-titres de l’auteur ou transcription locale disponible. Ne pas multiplier les tentatives identiques ni réinstaller des outils pour une capacité déjà couverte.

## Procédure efficace

1. Décomposer la narration validée en beats : temps de narration, action visible, émotion, format, durée utile. Chercher « deux personnes marchent sur un sentier en forêt » plutôt que « aventure ».
2. Réutiliser les médias présents. Pour les nouveaux plans, faire une recherche ciblée Pexels/Pixabay puis Mixkit si utile. Exclure les résultats sponsorisés payants. Identifier explicitement les contenus signalés comme générés par IA.
3. Inspecter quelques candidats avant téléchargement : action, mouvement, cadrage, orientation, place du sujet, logos, personnes et texte incrusté. Ne pas télécharger toute une page.
4. Employer Sites API si ses clés et sa session sont disponibles. Si le preflight échoue, noter l’échec de cette route puis utiliser un parcours public autorisé. Une limite d’API n’est pas une limite de licence, de navigateur ou de CDN.
5. Relever l’URL de téléchargement réellement observée dans un lien officiel, le DOM de la page ou un outil de téléchargement. Ne jamais deviner un nom CDN ou présenter une miniature comme l’original.
6. Geler le fichier local et sa provenance : fournisseur, titre, créateur, page, URL observée/date, licence/date, route réelle, usage, SHA-256, dimensions, durée, audio et éventuels crédits.
7. Obtenir des segments minutés pour les passages parlés; préparer des coupes avec une petite marge. Examiner aussi les actions muettes : une transcription seule ne décrit pas l’image.
8. Montrer les fichiers obtenus avec des lecteurs/aperçus, sources et téléchargements. Ne pas terminer par une liste de blocages ou de simples liens de recherche.
9. Pour une production, ranger les médias dans le dossier canonique existant, documenter l’usage précis et revoir les raccords dans CapCut. Les tests système peuvent rester dans work/media-research-tests; ils ne créent pas de nouvelle identité de production.

## Exigences éditoriales : diversité, correspondance sémantique et anti-répétition

Le B-roll et les médias de recherche ne doivent jamais être traités comme un simple « papier peint » visant à combler mécaniquement des secondes sur une timeline. Pour tout projet, l'agent doit respecter les obligations suivantes :

1. **Interdiction formelle du « papier peint » et plafond de réutilisation :**
   - **Règle anti-boucle :** Il est strictement interdit de réutiliser un même média (photo ou vidéo) plus de **2 fois** dans l'ensemble d'une vidéo, et jamais consécutivement ni dans le même chapitre/acte.
   - **Plafond d'exposition d'une image fixe :** Une image fixe animée par un zoom ou un panoramique lent (effet Ken Burns) ne peut pas excéder **4 à 6 secondes consécutives** sans coupe, schéma, titrage actif ou action graphique. L'effet Ken Burns ne transforme pas une photographie en plan vidéo.
   - **Diversité minimale obligatoire :** Dans tout format narratif, documentaire ou dynamique, respecter un ratio plancher de **4 à 8 actifs visuels distincts par minute de narration** (soit, pour un format long de 15 minutes, un minimum absolu de 40 à 60 sources différentes, et non une poignée de photos recyclées en boucle).

2. **Correspondance sémantique stricte (Image ↔ Beat narratif) :**
   - Les requêtes de recherche doivent cibler les **actions concrètes, objets, faits techniques et métaphores directes** du beat en cours (ex. balistique, microscope, scellé judiciaire, dossier d'archives, gyrophare d'urgence, route précise), et non des catégories génériques vagues (« mountain », « forest »).
   - Il est formellement interdit d'illustrer un fait technique, dramatique ou procédural par un paysage générique passif sous prétexte d'ancrage régional.

3. **Respect obligatoire de la stratégie multi-matières (Approche hybride) :**
   - Si le plan de production ([`plan.md`](./03-video-capcut-medias.md)) prévoit une approche hybride (ex. B-roll + Motion Design / infographies + illustrations Google Flow) : l'agent ne peut pas abandonner les volets les plus exigeants pour ne livrer que du stock B-roll.
   - Les plages destinées aux fiches d'indices, frises chronologiques, cartes ou visuels Flow doivent être traitées comme telles ou réservées dans la partition; elles ne sont pas écrasées sous du B-roll de remplacement.

4. **Table de justification éditoriale avant injection :**
   - Avant de placer des médias sur la timeline de la composition ou dans le document Visuels, l'agent consigne une table de sélection vérifiée : `Timecode` | `Extrait narration` | `Actif proposé (titre, fournisseur, ID)` | `Type (B-roll, Motion, Flow, archive)` | `Justification de pertinence sémantique`.
   - L'arrêt à la première approximation fonctionnelle (ex. télécharger 5 images génériques pour meubler 15 minutes) constitue un échec de réalisation.

## Livraison des visuels et intégration dans le montage

Le document **Studio de montage → Visuels** est un sas de catalogage et d'alignement éditorial rattaché à une **chronologie (`Composition`)**; **ce n'est pas le livrable final d'une tâche d'illustration ou de réalisation vidéo**. L'utilisateur ne doit jamais être laissé devant une collection de fiches abstraites ou un écran sans lecture possible.

0. **Règle d’isolation par chronologie (Nouvelles recherches dans une autre chronologie) :**
   - Chaque nouvelle recherche visuelle (2ᵉ, 3ᵉ passe, etc.) doit être présentée dans **une autre chronologie** (chronologie cible dédiée via `--composition-id <id>` ou création d’une nouvelle chronologie via `--new-chronology`), afin de ne jamais écraser ni mélanger les propositions et placements d’une recherche précédente.
   - Chaque onglet de chronologie dans **Vues du studio → Visuels** conserve sa propre **Galerie visuelle** et sa propre piste **`Visuels · Recherche`**, ainsi que les pistes réelles de son montage.
   - Pour combiner des résultats d’une chronologie à une autre (et vice versa), utiliser les actions de piste (**Copier la piste**, **Coller…**, **Transférer vers une chronologie…**) disponibles sur les pistes de **Montage vidéo** et de **Vues du studio → Visuels**.

1. **Obligation de fichiers locaux réels (Interdiction des fiches « Idée » ou « Référence » vides) :**
   - Quand l’agent recherche des B-rolls ou des éléments pour réaliser/illustrer une vidéo, il a l'obligation de **télécharger les médias réels** dans le dossier canonique du projet (`medias/<folderId>/01_sources/images` ou `b-roll`).
   - L'utilisation de `kind: "idea"` (simple intention textuelle) ou `kind: "reference"` (URL externe sans fichier local téléchargé) est formellement **interdite** pour conclure une tâche d'illustration. Seuls les types `image` et `video` disposant d'un fichier présent sur le disque (`media_path` et `media_sha256`) sont admissibles.
   - Les métadonnées (créateur, fournisseur, licence vérifiée, source) doivent être obligatoirement renseignées dans le reçu et la fiche pour chaque média libre téléchargé.

2. **Calage temporel et placements obligatoires (Fin des « 0 placements ») :**
   - Chaque média retenu doit être immédiatement associé à ses passages de narration avec un minutage précis (`start_us`, `end_us`).
   - L'agent ne doit jamais laisser un document avec `0 placements` : la timeline doit refléter la proposition ordonnée et calée sur la voix.

3. **Intégration effective dans la Composition de « Montage vidéo » :**
   - Dès lors que les médias sont téléchargés et minutés, l'agent doit les intégrer dans la `Composition` active du projet (sur les pistes vidéo/image de **Montage vidéo**).
   - L'utilisateur doit pouvoir ouvrir l'onglet **Montage vidéo**, voir les plans posés sur la voix, et **appuyer sur Play / Espace pour regarder la vidéo avancer immédiatement**.

4. **Vérification par rendu de contrôle (Aperçu vidéo obligatoire) :**
   - L'agent doit obligatoirement générer un export de prévisualisation (MP4 240p ou 360p) couvrant au minimum le premier acte / les 2 à 3 premières minutes de la vidéo, conformément à [03 — CapCut et médias](./03-video-capcut-medias.md).
   - La tâche ne peut être déclarée terminée qu'après vérification visuelle de cet export. Le message final à l'utilisateur doit indiquer : les plans trouvés, leur intégration dans Montage vidéo, et le fait que le rendu est immédiatement lisible dans le lecteur.

## Sites natif : contrat API

Lire [sites-integration.md](../../native/track-content-desktop/docs/sites-integration.md). Le flux reste :

~~~text
TrackContentDesktop.exe sites catalog
TrackContentDesktop.exe sites preflight <request.json>
TrackContentDesktop.exe sites submit <request.json>
TrackContentDesktop.exe sites task <request_id>
~~~

Demande v1 : schema_version, request_id unique, `project_id` égal au `projectId` canonique actif (pas au numéro de dossier), provider pexels/pixabay, action media.search et params media_type/query/per_page/page. Le précontrôle vérifie le registre Desktop actif et garde la compatibilité des anciens projets natifs. Après sélection, media.download reprend source_request_id et media_id. La session Sites doit réclamer les demandes en file. available_with_api_key décrit une capacité; seul le preflight confirme les prérequis. Les clés restent dans le Gestionnaire d’informations d’identification Windows. Réutiliser une recherche Sites exactement identique pendant les 24 h de cache; la réponse annonce `cache_hit` et le `request_id` source à employer pour les téléchargements.

Le navigateur CEF de Sites peut être contrôlé lorsque `browser cdp` expose `chrome_sites` en mode contrôlé. Si son endpoint manque, le diagnostiquer et initialiser la surface selon [le contrat live](../../native/track-content-desktop/docs/agent-first/live-control.md). La sélection du contexte suit le fichier 07.

## YouTube : recherche, transcription, compréhension et coupe

- Rechercher la vidéo et vérifier sa chaîne, son titre et sa licence auprès de l’auteur. Une présence sur YouTube ne suffit pas à établir des droits de réutilisation.
- Dans CEF intégré, vérifier la page `/watch`, ouvrir le panneau de transcription disponible et relever les segments avec leurs débuts par CDP. Conserver la langue, les timecodes et la route; ne pas inventer des fins de segments absentes. L’export TXT `content.exportYouTubeTranscript` reste un résultat historique du navigateur MCP, sans équivalent CEF vérifié.
- Le test Sintel a exporté 26 segments français; les débuts sont arrondis à la seconde. Le SRT officiel français comporte 26 segments avec début et fin à la milliseconde. Les formulations françaises diffèrent légèrement; ne pas fusionner silencieusement les deux textes.
- Exemple vérifié : la réplique « Je recherche quelqu’un » correspond au SRT 00:02:15,000 → 00:02:17,500. La plage demandée est 00:02:14,750 → 00:02:17,850. À 24 i/s, la fin encodée tombe à 00:02:17,875, soit 75 images et 3,125 s; conserver cette quantification dans le relevé. Le fichier source vient de download.blender.org, pas d’un téléchargeur YouTube.
- Si l’export navigateur échoue : inspecter l’état réel, essayer le panneau de transcription disponible ou les sous-titres publiés par l’auteur. Pour un fichier autorisé déjà présent dans le brouillon lié, utiliser speech.sources → speech.preflight → speech.analyze. Ne pas envoyer une URL distante ou un chemin arbitraire au runner speech.
- Vérifier le geste, le contexte avant/après, les changements de plan et l’audio. La coupe proposée reste à écouter et à revoir; les bornes d’un sous-titre ne garantissent pas un raccord esthétique.
- Distinguer trois bases : narration du montage; vidéo source complète; fichier local découpé. Pour une coupe source à 134750 ms, une phrase à 135000 ms commence à 250 ms dans le fichier local. Conserver cet offset.
- Les API Google sont un autre contrat : search.list fournit des métadonnées; captions.download exige l’autorisation de modifier la vidéo. Ces limites API ne décrivent pas l’export de page ni les SRT mis à disposition par l’auteur. Respecter les [règles API](https://developers.google.com/youtube/terms/developer-policies) quand cette route est utilisée.

## Clip.Cafe : repérage concret et statut de référence

Le test a récupéré la [scène du Hobbit](https://clip.cafe/the-hobbit-an-unexpected-journey-2012/thorin-go-go-go/), son MP4 public et son SRT court. La page indique 01:55:55 dans le film; ce repère dépend de l’édition et n’est pas vérifié dans une copie du film complet.

Le SRT téléchargé commence à 1,500 s; la page affiche 1,000 s pour la même première réplique. Les trois segments présentent un décalage de 500 ms. Garder les deux sources et leur base temporelle, écouter le fichier puis appliquer seulement un offset effectivement vérifié.

Les [conditions du site](https://clip.cafe/termsandconditions/?lang=en) ne constituent pas une licence générale de production. Marquer ces fichiers reference_only. Ne pas utiliser l’accès PRO ou la notion de fair use comme approbation automatique d’une publication. Pour insérer une scène dans une production, documenter une source et des droits adaptés à cet usage ou choisir une alternative libre.

## Commandes réutilisables du dépôt

Les trois modules ont des responsabilités séparées :

- [media-research-core.mjs](../../tools/media-research-core.mjs) : provenance obligatoire, chemins confinés au manifeste ou au hub, acquisition limitée à des hôtes documentés, MIME et taille vérifiés, téléchargement atomique, SHA-256, lecture SRT et calcul des marges.
- [media-research-review.mjs](../../tools/media-research-review.mjs) : inspection FFprobe/FFmpeg sous ordonnanceur; les médias acquis et vignettes résident dans `medias/<folderId>/`, tandis que report.json, gallery.html, reçus et manifests restent textuels.
- [media-research-gallery.mjs](../../tools/media-research-gallery.mjs) : galerie locale en lecture seule sur 127.0.0.1:3777, uniquement pour les fichiers du rapport; lit les médias de `medias/<folderId>/` avec requêtes Range.

Utiliser [le manifeste d’acquisition](../../tools/video-production/media-acquisition-manifest.example.json) pour les fichiers choisis. Chaque URL doit avoir été observée; le script ne recherche pas automatiquement les sites. Copier le modèle dans le dossier de recherche du projet avant de l’adapter. Le [manifeste par beat](../../tools/video-production/media-research-manifest.example.json) reste le relevé éditorial narration→asset.

~~~text
pnpm run video:media-research --manifest <recherche.json> --local-project-id <folderId>
pnpm run video:media-research --manifest <recherche.json> --local-project-id <folderId> --acquire
pnpm run video:media-gallery --manifest <recherche.json>
~~~

Le mode par défaut contrôle les fichiers présents dans `medias/<folderId>/`; `--local-project-id` est requis pour un manifeste sous `work/` et se déduit d’un manifeste sous `project/<folderId>/`. `--acquire` ne télécharge que les fichiers absents, au maximum 100 Mio par fichier et 20 médias par manifeste, sans réécrire ceux déjà acquis. Le script met à jour le chemin `localPath` du manifeste vers le hub et conserve le reçu JSON dans `project/<folderId>/production/media/receipts/`. Les redirections restent dans les hôtes du fournisseur. Pour une vidéo longue autorisée, préparer une extraction ciblée avec FFmpeg plutôt que dépasser la limite ou télécharger arbitrairement un master entier. Aucun téléchargement à partir d’une URL YouTube n’est implémenté ici.

Les commandes enregistrées sont video.media-research-review (mode review/acquire) et video.media-research-gallery. Utiliser le gestionnaire de scripts et son contexte Desktop lorsqu’une production est choisie; les écritures suivent son contrat de confirmation. Ne pas demander une nouvelle permission de recherche quand elle a déjà été donnée. Un run direct de test ne devient pas automatiquement un résultat enregistré dans Desktop.

Le runtime livré contient FFmpeg/FFprobe. Vérifier leur présence et les encodeurs disponibles : pendant le test, ffmpeg-static pointait vers un fichier absent et libx264 n’était pas livré. L’extraction a réussi avec le runtime natif et libopenh264. Aucun binaire ou abonnement supplémentaire n’a été installé.

La galerie est temporaire tant que son processus tourne; ses fichiers et le rapport restent persistants. Elle peut être ouverte dans CEF intégré à Sites et médias; ne pas la publier sur internet, notamment avec des références Clip.Cafe. Les propositions de production se déposent ensuite selon le fichier 07.

## Sources primaires

- [Pexels licence](https://www.pexels.com/license/), [API](https://www.pexels.com/api/documentation/), [création de clé](https://www.pexels.com/api/key/) et [état des émissions de clés](https://help.pexels.com/hc/en-us/articles/900004904026-How-do-I-get-an-API-key).
- [Pixabay licence](https://pixabay.com/service/license-summary/) et [API, clé, limites et cache](https://pixabay.com/api/docs/).
- [Mixkit licences](https://mixkit.co/license/).
- [Blender Sintel : téléchargements](https://durian.blender.org/download/), [licence et crédits](https://durian.blender.org/about/), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/).
- [YouTube recherche API](https://developers.google.com/youtube/v3/docs/search/list), [sous-titres API](https://developers.google.com/youtube/v3/docs/captions/download).
- [Clip.Cafe conditions](https://clip.cafe/termsandconditions/?lang=en).
- [Coverr MCP](https://api.coverr.co/docs/mcp/) et [accès API](https://api.coverr.co/docs/start/).
- [Openverse API](https://api.openverse.org/v1/) et [vérification des licences](https://docs.openverse.org/api/reference/made_with_ov.html).
