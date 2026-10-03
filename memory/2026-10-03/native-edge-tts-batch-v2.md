# Contrat natif Edge TTS batch v2

## Faits observés

- Le runner natif `tools/native-tts-runner.mjs` acceptait les demandes à profil unique v1. La génération v1 restait réservée à Track Content Desktop et au bail partagé `voice-tts`.
- `/tools` sait comparer quatre profils vocales, alors que le formulaire Desktop ne soumet pas encore un lot de quatre profils.
- Le nouveau contrat JSON v2 est réservé aux auditions courtes et lie le lot ainsi que chacun des quatre profils au même `project_id` et au texte, à la langue et à la voix partagés.
- L’exécution séquentielle conserve les sorties de profils terminés. Le reçu déclare le profil en échec et ceux non lancés; il ne reprend ni le texte de l’audition ni le message brut de l’erreur.
- L’interface `src/app.rs` crée encore uniquement une demande v1. Son chargeur de métadonnées exige `request_id`, son contrôleur de précontrôle exige `requestId`, et l’ingestion SQLite valide uniquement `track-content-voice-tts-result-v1`; le lot v2 ne peut donc pas être utilisé dans le parcours Desktop complet.

## Cause confirmée

- Le runner lisait toujours le JSON comme une demande v1. Ajouter uniquement un schéma batch n’aurait donc pas rendu le contrat v2 exécutable.
- L’ajout de v2 au runner ne suffit pas à porter le flux: l’interface, son contrôle des métadonnées/préflight et le reçu d’artefacts persistent chacun leur contrat v1.
- Lors du premier test, le texte prévu pour dépasser 1 500 caractères ne faisait que 1 200 caractères. Une deuxième assertion recherchait « batch v2 » alors que le registre disait seulement « audition groupée v2 ». Ces deux échecs étaient des défauts du jeu d’essai et de sa correspondance documentaire, pas un défaut dans la limite d’audition.

## Résolution appliquée

- `readRequest` route maintenant le schéma v2 vers `normalizeTtsBatchRequest`, tout en préservant le chemin v1. `normalizeTtsPayload` est partagé avec le test pour couvrir le dispatch de versions réellement utilisé par le lecteur de fichier.
- Le normaliseur impose quatre profils dans l’ordre `natural`, `warm`, `clear`, `dynamic`, quatre UUID de profil distincts du UUID du lot, la liaison exacte du projet, l’usage audition seulement, les six réglages et les règles d’extrait court.
- Le précontrôle vérifie les dépendances Edge TTS/FFmpeg sans envoyer le texte et réserve l’estimation disque pour les quatre sorties. La génération réutilise l’approbation Desktop et le bail existants.
- Les reçus énumèrent les quatre profils dans l’ordre canonique et sanitizent l’échec pour ne pas exposer de texte source. Le registre, le guide vidéo, le manifeste de fichiers critiques et le smoke installé incluent maintenant le contrat v2.
- Le test trop court a été porté à 1 600 caractères et la description du registre a été rendue explicite sur le batch v2.

## Prévention à conserver

- Ajouter un schéma sans brancher le parseur du runner est insuffisant; tester le chemin de lecture réel ainsi que le normaliseur.
- Les limites textuelles doivent être vérifiées avec des longueurs comptées, pas une estimation visuelle.
- Tester les reçus avec un faux échec qui contient le texte fourni afin de confirmer qu’il ne fuit pas dans le JSON retourné.
- Ne jamais transformer une panne Edge TTS en repli automatique vers Kokoro; le batch demeure audition-only et la narration complète reste mono-profil après validation dans Desktop.

## Validation réalisée

- `node --check` a réussi pour le runner, ses tests et le registre des scripts.
- `tests/native-tts-runner.test.mjs` : 15/15 réussis sous le scheduler partagé (512 Mio, un thread CPU, verrou `voice-tts`); la suite n’a fait aucun appel Edge TTS ni génération audio.
- Le statut scheduler après la suite montrait 15 072 Mio libres, la réserve minimale de 8 192 Mio et aucun bail actif; cette valeur libre est un instantané et non une mesure de pic.

## Limites restantes

- L’intégration UI v2 vient d’être codée et documentée, mais les tests Rust de l’ingestion attendent le gel des changements partagés; aucune compilation Cargo de cette intégration n’a été faite.
- Le ZIP et le smoke d’installation doivent être reconstruits et validés après stabilisation des modifications partagées.
- Aucune synthèse Edge TTS réelle, écoute Windows ni vérification visuelle GUI n’a été réalisée dans cette tranche.

## Mise à jour du raccord Desktop — 3 octobre 2026

### Faits observés

- `app.rs` ne reconnaissait auparavant que la demande v1 et le champ `requestId` du préflight; aucun résultat individuel n’était extrait d’un reçu batch.
- Le batch généré par le runner possède un identifiant de lot distinct, quatre identifiants d’audition ordonnés, un tableau de préflight interne et un reçu qui contient les profils finis, l’échec éventuel et les profils non lancés.
- Le projet a d’autres changements simultanés dans `app.rs` et Cargo; le coordinateur a interdit les builds avant le gel partagé.

### Cause confirmée

- Le parcours v2 n’était pas un simple changement de formulaire : le chargeur, le garde de préflight, l’ingestion du reçu, le registre SQLite et le sélecteur d’audition doivent conserver la même liaison `projectId`/empreinte/identifiant de profil.
- Une commande `node --input-type=module -e '…'` a échoué avant l’exécution des contrôles : l’enveloppe de shell Windows a retiré les guillemets imbriqués et Node a reçu un import ESM invalide. Aucun script ni test n’avait démarré lors de cette erreur.

### Résolution appliquée

- Le formulaire peut maintenant créer une demande batch v2 avec les quatre profils et réglages distincts; le chargeur restaure ces paramètres à partir de la dernière demande locale.
- Le contrôle UI recharge et relit les métadonnées locales, lie le préflight simple ou batch à la demande réelle et vérifie chaque profil interne, ses réglages, son projet et son empreinte avant d’autoriser la génération.
- Le validateur des résultats vérifie la liaison du lot, l’ordre canonique, les compteurs, le préfixe de profils terminés, l’échec unique, les profils non lancés, chaque reçu individuel et ses trois fichiers par nom, type MIME, taille et SHA-256. Il refuse le batch complet si les artefacts aplatis ne sont pas égaux aux reçus individuels.
- Les fichiers des profils terminés sont inscrits ensemble avec l’opération SQLite; un résultat partiel reste en statut d’opération `failed` tout en conservant ses sorties valides. L’historique expose séparément les profils terminés et autorise la sélection/écoute puis la validation d’un profil exact pour la narration individuelle.
- Le runner ajoute au reçu individuel la clé de voix et la langue demandées afin que le Desktop restaure ces réglages après écoute. Les reçus historiques peuvent encore utiliser les libellés de voix connus pour retrouver le sélecteur.
- Après l’erreur d’enveloppe inline, les vérifications ont été déplacées dans un lanceur `.mjs` temporaire qui appelle `runLocalCommand` sous le scheduler; le verrou `voice-tts` couvre les processus Node enfants.

### Prévention à conserver

- Sous Windows, ne pas injecter de modules ESM complexes dans `node -e` à travers des guillemets imbriqués; utiliser un fichier temporaire `.mjs` appelé par `pnpm exec node`, puis le supprimer après la validation.
- Vérifier le statut du scheduler après les contrôles et confirmer qu’aucun bail ne reste actif; l’exécution des tests ne remplace pas l’assertion de statut.
- Pour tout reçu groupé, contrôler ensemble la liste aplatie et les reçus source, et n’inscrire que les profils finis dont les trois sorties ont été vérifiées.

### Validation réalisée

- `node --check` runner et tests : réussi.
- `tests/native-tts-runner.test.mjs` : 18/18 sous scheduler, demande 512 Mio, 1 thread et verrou `voice-tts`; aucun réseau Edge TTS ni fichier audio produit.
- `pnpm run scripts:doctor` : catalogue cohérent, 88 scripts agents, 5 raccourcis et 66 commandes `pnpm`.
- `git diff --check` sur tout le workspace : code 0, aucun espace final ou marqueur de conflit; Git signale seulement des transitions LF/CRLF sur les fichiers modifiés.
- Statut lu après les tests depuis le scheduler : `active: []`, 13 526 Mio disponibles au relevé et réserve minimale de 8 192 Mio; la mémoire disponible est un instantané, pas un pic mesuré.
- `git diff --check` ciblé ne signale pas de problème d’espacement; il affiche uniquement les avertissements de conversion LF/CRLF de Git pour les fichiers touchés.
- Tests Rust synthétiques ajoutés pour le préflight individuel des quatre profils et pour l’inscription d’un reçu partiel avec sorties vérifiées; non exécutés faute de gel partagé.
- Cargo, assemblage/installation du paquet, parcours GUI, lecture audio et génération Edge TTS réelle non vérifiés.

### Ligne de synthèse destinée à `memory/index.md`

- 2026-10-03 — Edge TTS batch v2 raccordé au Desktop (formulaire/réglages/chargement, préflight lié, reçus complets/partiels vérifiés, artefacts SQLite et sélection après écoute); Node 18/18, doctor 88/5/66 et diff-check passent; tests Rust, GUI/audio réel et paquet attendent le gel partagé.
