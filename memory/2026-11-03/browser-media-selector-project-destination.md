# Sélection et téléchargement des médias : destination projet

## Demande et faits confirmés

La capture utilisateur montre le bouton de sélection dans Navigateur et le message « Les données métier de ce projet ne sont pas importées dans Desktop ». Le code associait la disponibilité du sélecteur à une ligne métier locale, à sa révision et à la vérification de la liaison CapCut. Le téléchargement ne doit pas exiger des médias déjà présents pour permettre de constituer ceux d’un projet.

L’audit du registre exécuté le 3 novembre confirme 14 identités synchronisées (13 actives, une archivée). `agent-control.mjs status` ne détecte aucune session live accessible; la capture utilisateur n’est donc pas présentée comme un écran du binaire reconstruit.

## Correction

- Sélection liée à la page CEF exacte (`targetId`), disponible sans projet. Le changement de destination conserve la sélection.
- Projet actif utilisé pour l’import. Sans destination, ouverture du panneau Projets docké, puis reprise après le choix; aucune ligne métier ni liaison CapCut n’est requise.
- Nouveau stockage navigateur par identité canonique active, indépendant des projets métier et de leurs révisions. Les catalogues fusionnent les anciens et nouveaux imports; reprise des anciens reçus conservée.
- Téléchargement contrôlé sans projet journalisé avec une destination vide; le fichier attend le choix puis son rattachement est figé dans un reçu atomique.
- Reprise du reçu après erreur de base : validation des fichiers, rattachement et vérification des références dans la même tentative.
- Téléchargement manuel CEF : politique média, événements et journal dédiés, worker propriétaire hors UI; pas de double ingestion avec le mode contrôlé. Les fichiers sans destination attendent un choix explicite, y compris après redémarrage. La sélection explicite du même projet est transmise au gestionnaire.
- Reprises automatiques bornées, puis reprise manuelle avec les reçus/fichiers existants; statut d’échec de transfert durable. Le panneau Projets peut être fermé sans se rouvrir à chaque polling. Les événements restent en attente si le worker est indisponible.
- Une demande d’import en attente de destination reste liée au même `targetId` et à la même page; une navigation ou la disparition de la sélection l’annule.

Les identités absentes/archivées, erreurs réseau/disque, médias non reconnus et limites de transfert restent des erreurs explicites, pas des exigences de préparation métier.

## Validation

- Registre : 14 identités synchronisées (13 actives, une archivée).
- Sélecteur JavaScript : 8/8 tests réussis.
- Runtime CEF Release : construction réussie; 32/32 tests réussis. Les tests OSR préexistants ont été remis au contrat d’autorisation courant afin d’exécuter cette suite.
- Desktop Rust : 780 réussis, zéro échec, quatre ignorés.
- Fixture profonde normalement ignorée : exécutée dans un profil neuf sous `work/`, 1/1 réussite. Elle crée seulement une identité synthétique locale, sans ligne métier ni liaison CapCut : PNG, ZIP, doublons, reçu durable, interruption de persistance par archive temporaire, reprise dans la même tentative et indépendance de révision.
- Contrôles `rustfmt` ciblés, syntaxe Node et `git diff --check` réussis.

Le bundle diagnostique final `e9cb353ac50bbc34852cd8345bd4a95c93f5a06693de4541171089833c0ef6e2` est compilé; son exécutable a l’empreinte SHA-256 `3e4e2ddc2c10620a0aef8584ff8d9b38fa7285b14777567f25920770762491ce` et embarque le runtime CEF protocole 8. Après autorisation explicite de l’utilisateur pour cette build complète, le raccourci utilisateur a été activé vers ce binaire et relu pour vérification. L’ancienne destination du raccourci est conservée dans `work/media-selector-activation-20261103.json`.

L’essai en fenêtre isolée `work/media-selector-window-20261103-04/report.json` valide 16/16 contrôles sur le bundle précédent `169d906c…`, y compris image téléchargée sans projet puis associée, vidéo MP4 avec octets exacts, sélection mixte, transfert blob, fermeture et absence de processus restants. La sélection du projet utilise une identité synthétique dans une racine de fixture, sans base métier ni modification des médias réels. Le bundle final ajoute le rattachement durable dès le choix du projet pendant un transfert en cours et l’état durable d’annulation; ce cas est testé par la suite Rust.

L’essai du bundle final `work/media-selector-window-20261103-06/report.json` confirme les contrôles fonctionnels de l’image, du MP4 et de la sélection. Le scénario global reste en échec : la fermeture WM_CLOSE du Desktop a réussi, mais un descendant CEF n’a pas quitté dans le délai du harnais, puis le nettoyage Win32 a retourné une erreur d’accès. Le PID signalé n’existait plus lors du contrôle ultérieur; l’origine du dépassement n’est pas établie. Le contrôle de nettoyage du harnais a été corrigé pour qu’une erreur de nettoyage ne soit plus comptée comme un succès. La nouvelle tentative `work/media-selector-window-20261103-07/report.json`, sur ce même binaire final, passe 16/16 contrôles, avec fermeture normale, aucun descendant à arrêter et aucun cadre Chromium autonome. L’image et le MP4 ont été vérifiés octet par octet dans le projet synthétique, sans données métier. Les petites fenêtres Chromium de type outil, non présentes dans la barre des tâches et rattachées au navigateur, sont comptées séparément par le harnais. Aucune session utilisateur réelle n’était accessible; ces essais ne valident pas une connexion Google Flow réelle.

## Activation

Le bundle `e9cb353…` est activé après autorisation explicite de l’utilisateur. Avant activation, le raccourci visait `1d29d641…`. Le répertoire contient de nombreux changements locaux préexistants, notamment Studio A/B/lecteur, récupération de médias, terminal et panneaux, inclus dans la même build et présentés à l’utilisateur avant son accord. Leur qualification ne peut pas être déduite des tests du sélecteur. La consigne d’activation figure dans `native/track-content-desktop/docs/agent-first/live-control.md`. L’empreinte de l’exécutable et la réussite des 16 contrôles de la fixture finale ont été relues avant activation; la nouvelle cible du raccourci et son dossier de travail ont été vérifiés après activation. Aucune session Desktop n’était détectée à ce moment et l’application n’a pas été lancée automatiquement.

La revue du délai de fermeture du run 06 indique que son budget de 30 s est partagé entre l’arrêt du Desktop et celui des descendants. Le processus signalé a disparu juste après l’erreur de nettoyage; la cause exacte reste une hypothèse de course de fermeture. Le run 07 sur le même bundle s’est terminé normalement avec zéro processus de test à arrêter.

## Audit final après demande de correction — 3 novembre 2026

La revue a trouvé que le bouton de reprise d’un téléchargement pouvait détourner le clic d’import d’une sélection Flow présente. L’interface sépare maintenant les deux actions. Un dernier audit des courses de contexte a aussi renforcé l’invalidation immédiate du projet pendant un changement, la provenance de page via `Page.frameNavigated` sur la session CEF active et les identifiants exacts de la sélection différée. Les snapshots périodiques ne réécrivent plus une URL plus récente. Les reprises manuelles persistantes comptent chaque tentative avant son lancement : trois relances automatiques au plus, puis reprise explicite du reçu/fichier.

Le pipeline de publication et le contrôleur d’état attendaient encore un runtime CEF protocole 8 alors que le runtime source et l’hôte sont au protocole 9. `Build-AgentUpdate.mjs` et `agent-control/core.mjs` vérifient maintenant le protocole 9. Les attentes de schéma de deux tests avaient elles aussi dérivé du schéma 9; elles vérifient maintenant la version courante et `CURRENT_SCHEMA_VERSION + 1`.

La première exécution complète a révélé quatre échecs (dont deux assertions Flow, deux attentes SQLite périmées). Après correction et réexécution : Desktop **787 réussis, 0 échec, 4 ignorés**; JavaScript Flow **38/38**; agent-control **14/14**; `rustfmt` et `git diff --check` passent. Le registre projet reste à 14 identités synchronisées.

Le nouveau bundle diagnostique `ec601ee52626a39205b7942cc9870f1b0d1637c567b938bcd7b65feca0d5a5c2` est construit avec CEF 9. Le [smoke média](../../work/media-selector-audit-20261103-08/report.json) passe **16/16** et confirme une destination différée pour un téléchargement sans projet, un projet registre sans données métier, une sélection mixte blob/data/HTTP image et vidéo, l’import exact du MP4, la conservation après import partiel et la fermeture normale; aucun processus fixture n’a été forcé. `agent-control status` ne trouve aucune session Desktop live. Aucun essai de connexion Google réelle n’a été fait.

Le raccourci Windows reste sur `e9cb353…`, car l’autorisation précédente nommait cette build précise. Le nouveau bundle inclut aussi des modifications locales Studio concurrentes non liées qui n’ont pas été revues dans cet audit; conformément au contrat live, le raccourci n’a pas été modifié.

## Défauts découverts pendant la validation

Le premier ajout de la recherche dans les deux catalogues utilisait `SELECT EXISTS` avec un contrôle `Option::is_some()`. SQLite retourne une ligne même pour `false`; cela déclarait une opération existante dans un autre projet. Le test d’isolation des opérations l’a détecté. La requête retourne désormais directement un booléen.

La fixture d’interruption a aussi révélé que le rapport d’échec ne contenait pas encore les références des artefacts. La reprise doit réinscrire ces références, puis les relire dans une connexion fraîche avant de déclarer le rattachement vérifié. Le test ZIP force ce cas et vérifie une réussite au premier essai de reprise.

## Prévention

Le contrat du parcours est documenté dans `native/track-content-desktop/docs/sites-integration.md`. Les tests protègent le projet sans données métier, la sélection sans projet, le choix de destination, l’isolation entre projets, les imports historiques et la reprise sans doublon.

## Audit correctif de suivi — 3 novembre 2026

Après activation, l’utilisateur a demandé un audit des cas de blocage et des corrections nécessaires. La revue ciblée a confirmé deux races de contexte et des trous de reprise : une sélection pouvait être remplacée pendant le dialogue de destination tout en gardant le même nombre d’éléments; un événement CEF retardé pouvait hériter du projet ou de la page courants au lieu de ceux du démarrage; une écriture de reçu échouée ne disposait pas toujours d’une reprise manuelle.

- Le sélecteur donne maintenant à chaque démarrage un identifiant de sélection distinct de son index. Le choix du projet et l’import revalident l’ensemble d’identifiants avant d’envoyer les médias.
- Le protocole CEF 9 transporte l’identifiant de page, l’URL de page et l’horodatage du démarrage. La destination des reçus manuels est recherchée dans l’historique projet à cet instant; les changements de projet passifs ne lient plus les reçus contrôlés sans choix explicite.
- Les téléchargements contrôlés signalent une reprise lorsqu’un reçu, l’import ou la récupération échoue. Les reçus annulés ne peuvent plus laisser un fichier partiel importable; les fichiers terminés sans reçu sont récupérables comme téléchargements sans destination.
- Les files de surface coalescent les états de navigation et conservent les événements de cycle de téléchargement lors des rafales d’événements.
- `project_context` ne vérifie que l’identité canonique synchronisée. Il ne demande ni médias déjà importés, ni ligne métier, ni révision, ni liaison CapCut; un projet vide reste une destination valide.

Validation de suivi : les tests JavaScript Flow passent 38/38; la suite CEF Release protocole 9 passe 33/33; les tests Rust ciblés Flow passent 115 réussis, zéro échec, deux ignorés. Une suite Desktop complète a exécuté 790 tests et révélé deux échecs dans la migration SQLite Studio : les tests attendent le schéma 7 alors que le code concurrent écrit le schéma 8. Après correction des deux défauts du sélecteur téléchargements trouvés par cette exécution, le test complet a été relancé, mais des sources Studio modifiées entre-temps empêchent la compilation : `script_visuals_store.rs` demande des champs absents de `ScriptVisualTransferRequest`, et `script_visuals_transfer.rs` omet des champs requis du reçu. La dernière lecture de `agent-control.mjs status` est également refusée, car l’outil attend encore le schéma 7. Les changements Studio et stockage ne relèvent pas de cette correction; ils ont été laissés intacts.

Le bundle installé n’a pas été remplacé pendant cet audit. La construction et l’activation du nouveau Desktop restent à reprendre lorsque les sources Studio se compileront ensemble; le raccourci n’a pas été repointé vers une build incomplète.
