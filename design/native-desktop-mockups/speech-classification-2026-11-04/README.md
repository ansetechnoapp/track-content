# Paroles et transcription — classement natif dans Montage vidéo

Audit comparatif, corrections et preuve visuelle des 4–5 novembre 2026.

## Source de référence et adaptation retenue

La capture de référence fournie par l’utilisateur présente **Paroles et transcription** comme un outil qui repère les paroles et les moments où une personne est visible, puis prépare leur suppression dans une timeline CapCut. Le besoin retenu ensuite est différent sur un point important : le parcours doit vivre dans le Studio de montage et ne doit ni ouvrir CapCut ni demander un projet CapCut.

Le Studio conserve le cœur utile de la référence — détection locale de la parole, repérage visuel d’une personne, relecture humaine — et transforme le résultat en **trois pistes natives classées** :

1. **Parole · personne visible**;
2. **Parole · aucune personne détectée**;
3. **Reste** — silence, musique, bruit et toute portion sans parole confirmée.

L’option est placée dans l’Inspecteur de **Montage vidéo** lorsque l’utilisateur sélectionne un clip vidéo. Elle analyse le fichier local et la portion source correspondant au clip, y compris son entrée source, sa durée et sa vitesse. Chaque segment parlé est relu et classé avant application. Une personne détectée à l’image n’est pas nécessairement la personne qui parle : le détecteur ne reconnaît pas le locuteur et ne lit pas les lèvres.

La création ajoute trois pistes cachées au montage courant. Elle référence le média existant, garde le clip original et son audio, et met en sourdine l’audio incorporé aux copies classées pour éviter une seconde piste sonore. La création est une seule modification annulable. L’affichage initialement caché évite de changer l’image avant que l’utilisateur choisisse quelles pistes montrer.

## Bilan comparatif métier — 5 novembre 2026

Le cœur de la détection a bien été repris; le comportement global n’est pas une copie à l’identique, car le parcours demandé ne doit pas utiliser CapCut.

| Règle | Ancien parcours | Studio natif |
|---|---|---|
| Confirmation des paroles | `normalizeSegments`, filtre INA, Whisper et VAD local | Réutilise les mêmes fonctions de confirmation, de filtre INA et les mêmes arguments Whisper/VAD |
| Réglages au démarrage | Normal, passages ambigus non conservés, micro-coupures fusionnées | Mêmes valeurs; les trois réglages sont visibles dans l’Inspecteur |
| Repérage visuel | Découpe les paroles entre humain visible et humain non détecté | Même découpage; si le détecteur échoue, le contexte est `unknown` et doit être choisi manuellement |
| Résultat | Décisions conserver/supprimer, puis exports et écriture CapCut | Revue du texte et des catégories, puis trois pistes natives pour le seul clip sélectionné |

Les assistants MediaInfo, PySceneDetect, la synchronisation de sous-titres et les exports propres à CapCut ne sont pas repris : ils ne sont pas nécessaires à la tâche de classement dans le montage natif. L’ancien parcours CapCut traite les occurrences du média dans son projet; le nouveau respecte la demande de l’utilisateur et analyse seulement l’occurrence vidéo choisie dans la timeline. En cas d’échec ou d’absence de chevauchement du filtre INA, le natif conserve les paroles confirmées par Whisper avec un avertissement plutôt que d’effacer les résultats.

Les tests de parité comparent maintenant les réglages par défaut et la normalisation sur un extrait déterministe, puis couvrent les frontières visuelles, les chevauchements et le contexte visuel inconnu. Ce sont des essais synthétiques : aucun rush parlé réel n’a été fourni pour exécuter les deux parcours côte à côte. Le parcours speech autonome historique renvoie HTTP 410; il n’existe donc pas de comparaison runtime directe possible avec ce parcours retiré.

## Cas vérifiés

- Clip muet ou sans parole confirmée : la portion entière est classée dans **Reste**.
- Détection humaine disponible : les plages parlées sont séparées selon la présence détectée d’une personne.
- Détection humaine indisponible : les segments restent **À vérifier**; l’utilisateur doit choisir leur catégorie avant l’application.
- Résultat périmé, clip changé, empreinte source différente ou identité de projet/composition différente : l’application est bloquée.
- Pistes déjà créées pour cette occurrence, moins de trois pistes libres, ou limite de clips dépassée : création refusée sans composition partiellement modifiée.
- Intervalles qui se chevauchent, bornes de clip et trous entre paroles : le planificateur produit une partition couvrant la durée du clip et refuse les catégories non résolues.

Le parcours Desktop importe directement le moteur autonome [`speech-composition-analysis.mjs`](../../../tools/speech-composition-analysis.mjs); il ne charge pas le serveur historique qui regroupe les services CapCut. Le choix FFmpeg suit l’ordre binaire configuré par Desktop, module facultatif `ffmpeg-static`, puis PATH; un échec d’import facultatif tente quand même le PATH. L’analyse garde les contrôles SHA-256 avant et après inférence. Le paquet ajoute le nouveau module à son manifeste de fichiers critiques.

## Corrections apportées pendant l’audit

- Le contrat de navigation Desktop acceptait déjà `montage_video` dans l’application, mais rejetait cette vue à sa validation d’entrée; la vue et son message d’erreur sont maintenant cohérents et couverts par un test.
- Une catégorie choisie pendant la vérification de l’empreinte pouvait être absente de l’instantané en attente. La revue visible et les intervalles qui seront appliqués restent maintenant synchronisés.
- La création des segments reparcourait toutes les plages à chaque frontière. Elle utilise maintenant un balayage d’événements triés, en **O(n log n)**.
- Le runner importait le monolithe `speech-removal-server.mjs`, ce qui chargeait aussi des dépendances CapCut et un import statique `ffmpeg-static`. Le runner utilise maintenant un module autonome; FFmpeg statique reste un recours dynamique facultatif en développement, après le binaire fourni par Desktop.
- La vidéo muette ne doit pas réserver les ressources lourdes de Whisper. Les ressources sont désormais réservées par les commandes d’analyse, après l’inspection du média; un test avec un budget mémoire volontairement insuffisant confirme le retour **Reste** sans bail lourd.
- Le test de migration des médias navigateur marquait une base de schéma 12 comme version 7 tout en conservant des tables des versions 8–12. Son fixture supprime maintenant ces tables avant de simuler une vraie version 7.

## Preuve visuelle du logiciel

![Capture live de Track Content — Montage vidéo, clip vidéo sélectionné, panneau Paroles et transcription et bouton Analyser la vidéo sélectionnée](live-montage-video-selected-clip.png)

Capture directe de l’application native en fonctionnement, 1920 × 1028 pixels, SHA-256 `84d942dcfe7238bdaae050d83e74d96ef0f664945386cfbb498803df67751b83`. Elle prouve que l’option réelle est présente dans **Montage vidéo**, sur l’Inspecteur du clip vidéo sélectionné. Le panneau est plus bas dans l’Inspecteur et demande un défilement vertical. Le clic n’a pas été lancé pendant la capture : cette image prouve le rendu et la disponibilité du bouton, pas l’exécution d’une transcription.

La capture provient de l’instance live avant les corrections de logique de cet audit; aucun code d’interface n’a été changé pendant ces corrections. Le build Desktop n’a pas été reconstruit ni réinstallé. La capture reste donc une preuve de présence dans le logiciel, pas un reçu post-build de la version corrigée.

## Vérification initiale — 4 novembre

- `node --test tests/speech-composition-analysis.test.mjs` : **4 réussis**; couvre les limites visuelles, le contexte inconnu, l’isolation des imports et la vidéo muette sans bail lourd.
- `cargo test --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2` sous le verrou Cargo partagé : **800 réussis, 0 échec, 4 ignorés**.
- ESLint ciblé, `rustfmt --check` ciblé et `git diff --check` passent.

Le moteur Whisper n’a pas été exécuté sur un vrai rush parlé au cours de cet audit. Le paquet propre n’a pas été construit ni installé; la disponibilité du détecteur visuel dans une installation vierge reste à qualifier. S’il manque, le flux reste utilisable après classement manuel des paroles.

## Vérification de parité — 5 novembre

- `pnpm exec node --test tests/speech-composition-analysis.test.mjs tests/speech-detection.test.mjs` : **18 réussis, 0 échec**. Les tests couvrent la parité métier et le budget de temps Whisper proportionnel à la durée du clip.
- `cargo test --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop editing_studio::workspace::composition_speech::tests -- --test-threads=1` : **3 réussis, 0 échec**; compilation Rust comprise. Le rapport devient périmé si l’un des trois réglages change.
- Le binaire de test fraîchement compilé, filtré sur `speech` : **19 réussis, 0 échec**; couvre aussi le partitionnement des trois pistes, les bornes source, les gaps, les chevauchements et les catégories non résolues.

Ces validations prouvent la parité de règles et l’intégration native côté code, pas encore une transcription de rush parlé réel ni une interaction vérifiée dans une build installée. La compilation des tests a émis des avertissements d’éléments inutilisés sans lien avec le module speech. `cargo fmt --check` et `git diff --check` passent; Git affiche seulement ses avis habituels de conversion LF/CRLF.

## Incident de délai Whisper — 5 novembre 2026

La capture utilisateur montre l’échec de `whisper-cli.exe` au seuil de **900 secondes** pendant le classement d’un clip dans **Montage vidéo**. La source visible dans la bibliothèque dure **1 268,692 s**; la composition dure **22:26**. Le profil Desktop ne conserve aucun reçu de cette analyse : la recherche dans ses logs, la base `operations` et `artifacts/composition-speech` n’a retrouvé ni horodatages, ni arguments effectifs, ni sortie temporaire. Le runner supprime le dossier de l’opération après un échec. Le message de la capture prouve le seuil dépassé, mais ne prouve pas à lui seul que Whisper était bloqué plutôt que simplement lent.

La cause corrigeable était la limite fixe de 15 minutes partagée par les commandes d’analyse. Whisper reçoit maintenant un délai adapté à la durée source : **4× la durée audio + 5 minutes**, avec un minimum égal à `TRACK_SPEECH_TIMEOUT_MS` et un plafond par défaut de quatre heures (`TRACK_WHISPER_TIMEOUT_MAX_MS`). Une limite directe reste disponible via `TRACK_WHISPER_TIMEOUT_MS`. Pour 1 268,692 secondes, le budget calculé est **5 374 768 ms**, soit environ **90 minutes**. Le panneau reçoit désormais un message de démarrage indiquant durée et budget, puis la durée réelle à la fin; en cas d’échec, le message inclut le budget et le temps écoulé.

Validation : **18 tests Node réussis**, dont un test du calcul du délai pour la durée affichée, de la limite maximale et de la surcharge explicite. Aucun nouveau rush parlé n’a été transcrit : les journaux de l’incident ne permettent pas de reconstituer la plage exacte, et l’analyse complète d’un clip d’environ 21 minutes est un calcul long. Le Desktop actuellement lancé est une build de développement qui charge le runner depuis ce dépôt; la correction JavaScript sera prise en compte au prochain clic sur **Analyser la vidéo sélectionnée**, sans recompilation Rust.
