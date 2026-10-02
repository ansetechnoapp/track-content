# Paroles Desktop — séparation vérifiée sur fixture

## Faits et causes confirmées

La première exécution de `speech.separate-copy` était bloquée par une comparaison avec `context.analysisVersion`, champ absent des arguments CLI. Les tests du parseur et du registre ne traversaient pas l’orchestration. Deux autres défauts restaient invisibles à ces tests : le reçu ne contenait pas `state.automationMode`, exigé par la GUI, et le rafraîchissement egui supprimait `reviewRequestPath`/`reviewRequestSha256` à chaque frame. Après changement de contexte, la remise à zéro de l’action empêchait aussi l’invalidation du plan restant.

La fixture manuelle avait deux erreurs distinctes du produit : elle utilisait un ID de matériau au lieu de l’ID `media-group-*` renvoyé par le catalogue, et sa timeline ne déclarait pas de plateforme prise en charge. Les gardes ont refusé ces entrées. Le profil corrigé utilise le format Windows international 9.2.x, schéma 360000; le refus de 9.5.x demeure testé. Aucun adaptateur n’a été élargi sans preuve.

L’adaptateur Python de séparation remplaçait les pistes vidéo. Cela conservait le brouillon source lorsque l’écriture visait une copie, mais ne préservait pas les pistes déjà présentes dans la copie. De plus, son sous-processus Python héritait d’une demande générique de 6144 Mio/deux threads incompatible avec le bail de copie de 512 Mio/un thread. Une confirmation manuelle des contextes visuels ne comportait pas non plus la provenance attendue par le service.

## Résolution

- Version compatible comparée à une constante explicite et motif de santé conservé dans l’erreur.
- Reçu comprenant l’état de copie; demande hashée conservée entre les frames et invalidée au changement de révision/projet/revue.
- Option Python `--preserve-original-tracks` utilisée exclusivement par le service natif pour `separate`. Les pistes originales gardent leurs champs, ordre et IDs; les nouvelles pistes et tous leurs segments ont des IDs distincts. L’écriture repasse les gardes, sauvegarde et synchronise les miroirs.
- Sous-processus de transformation JSON déclaré à 512 Mio/un thread avec le verrou `capcut-write`; les commandes d’inférence gardent leur budget lourd.
- Contextes explicitement revus marqués `status: reviewed`, `source: desktop-confirmed-review`; cette provenance est acceptée uniquement dans le worker natif et chaque plage doit encore avoir un contexte connu. Ne pas présenter cette revue comme une détection automatique.
- Sauvegarde des métadonnées CapCut sous `Desktop/backups/capcut-comparison` et médias Comparaison sous `Desktop/artifacts/comparison/media`, pour survivre à une mise à jour/désinstallation. Le produit web conserve son chemin historique.

## Validation

- Rust : 122 réussis, zéro échec, un ignoré; test de la demande conservée sur plusieurs frames puis invalidée à la nouvelle révision.
- Node : huit tests runner et quatre tests de contrat web passent. Le contrat web cherchait encore les voix dans le serveur après leur extraction dans `tts-voice-catalog.mjs`; il vérifie désormais le catalogue et son import.
- Python : 22 tests passent, dont ajout des pistes sans modification des originales, unicité des segments, synchronisation des miroirs et refus d’une version non prise en charge.
- Harness `packaging/test-speech-separation-runtime.mjs` exécuté sur installation diagnostique isolée avec sources mises à jour, hors brouillons utilisateur. Deux contextes synthétiques confirmés, demande altérée refusée, copie exacte distincte, 12 pistes ajoutées à quatre pistes vidéo, sauvegarde/miroirs/rapport SHA-256 vérifiés; original et liaison SQLite du runner inchangés.
- Reçu : `Desktop/artifacts/speech/separation-smoke/9656b195-fd54-4a68-b760-5346d709fc68/validation.json` dans le profil temporaire `track-content-runtime-package-test-82c89e674d1c4a489f1ed892cfee5e7f`. `startedAt: 2026-10-02T21:57:34.451Z`, `completedAt: 2026-10-02T21:58:14.892Z`. Ces horodatages délimitent le sous-processus du test, pas une exécution du gestionnaire de scripts; ne pas en déduire une durée GUI ou un gain de performance.
- Le test est intégré au smoke officiel et son fichier au manifeste d’intégrité. Le smoke du dossier figé r39 a maintenant terminé avec le code 0 : installation isolée, GUI/SQLite, CLI 18/2/84, séparation Paroles, rendu HyperFrames MP4/WebM et annulation active, chargement Whisper/VAD, désinstallation avec conservation des données. La séparation de ce passage a été délimitée par `startedAt: 2026-10-02T22:29:39.426Z` et `completedAt: 2026-10-02T22:30:07.645Z`; ce sont des horodatages du harness, pas du gestionnaire ni d’un parcours GUI. Le ZIP reste à contrôler. Aucune timeline CapCut utilisateur n’a été modifiée.

## Prévention et limites

## Incident d’assemblage concurrent

Le premier assemblage r38 a échoué avant le ZIP : `Cargo.toml`/`main.rs`/`storage.rs` ont été modifiés par le chat actif « Choisir la technologie de contrôle » alors que r38 avait déjà copié ses sources. La nouvelle déclaration `sites`, ses dépendances et le lockfile n’étaient pas encore cohérents; Cargo a correctement refusé `--locked`. La cause d’assemblage est que le packager compilait le checkout vivant après avoir copié le staging. Aucun changement concurrent n’a été annulé.

Le packager compile maintenant le manifeste Cargo du staging, choisit explicitement son target de compilation et peut recevoir `-SourceRoot` pour reprendre un snapshot cohérent. r39 est lancé depuis le staging préservé de r38, dont le Cargo.toml/lockfile/main.rs sont ceux de la version Paroles validée. Les fichiers serveur Paroles, adaptateur Python/registre et catalogue vocal sont ajoutés aux empreintes critiques. Le chat de nettoyage a indiqué conserver le staging actif; une demande d’autorisation de coordination des deux chats a été présentée dans le chat de migration.

### Limites de livraison

La première compilation isolée r39 a révélé 14 ressources `include_bytes!` absentes du staging (HyperFrames et stickman), jusqu’ici trouvées seulement dans le dépôt vivant. Le diagnostic est conservé dans `dist-native-20261002-r39/cargo.failed-assets.stderr.txt`. Le packager précontrôle et copie maintenant ces ressources, puis les ajoute aux empreintes critiques. Une reprise bornée à un vrai dossier `.staging-*` directement sous `OutputRoot` évite de recréer toutes les dépendances après cet échec; les gardes et `--locked` ne sont pas contournés. Le test du verrou exclusif et la syntaxe PowerShell passent. Les tests Comparaison et scheduler hérités passent 10/10.

Les tests de catalogue/parseur ne suffisent pas : conserver un parcours installé complet sur fixture, un test de stabilité des entrées entre les frames et un reçu vérifié de bout en bout. Ne pas élargir les budgets hérités ou contourner une garde pour faire passer une fixture incorrecte. Ne pas stocker les sauvegardes durables dans le dossier du programme.

Whisper était initialement en attente faute de mémoire libre. La disponibilité est ensuite remontée à 14 469 Mio observés, dépassant les 14 336 Mio requis; son chargement CPU et VAD ont passé sans changement des gardes. L’échantillonnage `dist-native-20261002-r39/runtime-smoke-resources.json` couvre seulement `22:31:08.367465Z` à `22:36:52.0415211Z`, pas l’installation ni tout le test : pics observés de somme des working sets 1 105 453 056 octets, mémoire privée 1 331 277 824 octets, CPU 40,203 % des huit processeurs logiques. Pages partagées éventuellement comptées plusieurs fois et processus courts éventuellement manqués; ne pas transformer ces valeurs en garanties ou en budget validé pour toute source Speech.

Une tentative de recopier le reçu de la nouvelle fixture après le succès a échoué : le harness avait déjà supprimé son profil temporaire, comportement prévu à la fin du smoke. La preuve de réussite est son code 0 et les assertions/messages enregistrés dans le fil; l’ancien profil diagnostique reste conservé. Pour conserver un reçu indépendant à l’avenir, l’exporter avant la désinstallation/nettoyage ou ajouter un emplacement de rapport au harness, puis le tester. Ne pas présenter un fichier temporaire supprimé comme une pièce encore disponible.

Le harness confirme le runner et les fichiers, pas une interaction humaine avec la GUI ni son échange final de liaison. L’atomicité de cette transaction est couverte par les tests Rust. Les 18 modules restent partiels; l’archive navigateur réelle, les autres parcours métier et l’installation sur un autre compte Windows ne sont pas encore validés. `/tools` reste actif.
