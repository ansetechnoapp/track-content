# Synchronisation mot par mot et copie CapCut — 10 septembre 2026

## Contexte

Le module Voix devait relier le texte envoyé à Edge TTS, l’audio produit et un seul mot visible à la fois dans CapCut.

## Symptôme observé

La commande Edge TTS standard produisait des sous-titres regroupés par phrase. Elle ne permettait donc pas d’afficher précisément le mot prononcé.

## Cause confirmée

`edge_tts.Communicate` expose des événements `WordBoundary` (offset et durée en unités de 100 ns), mais l’interface CLI utilisée auparavant demandait les frontières de phrase.

## Résolution

- Ajout de `tools/edge-tts-word-sync.py`, exécuté uniquement avec l’environnement Python TTS local, pour générer MP3 et cues WordBoundary dans la même passe.
- Ajout de `tools/word-subtitles.mjs` pour valider les intervalles, calculer l’audit et produire un SRT mot par mot sans prolonger les mots pendant les pauses.
- Le serveur expose `wordCues`, `wordTimingAudit`, `subtitleUrl` et les routes audio/SRT TTS et nettoyage.
- Le nettoyage d’une voix générée conserve les cues uniquement si l’empreinte audio correspond et si la variation de durée est inférieure ou égale à 50 ms.
- Ajout de `tools/capcut-voice-sync-service.mjs` : préflight titre exact + CapCut fermé, clonage sûr, piste audio de la voix propre et piste texte « VOIX OFF · MOTS SYNCHRONISÉS · BAS SÉCURISÉ » avec un segment par mot.
- Audit senior ajouté : génération déterministe des miroirs, réservation anti-course par `operationId` et empreinte de contenu, vérification post-écriture de chaque segment et rollback automatique de la copie/index CapCut si un contrôle échoue.
- Correction du format CapCut réel : le WAV est inscrit dans `draft_meta_info.json` et l’entrée `root_meta_info.json` est réalignée sur la taille/durée ; les dialectes `extract_music` et `subtitle` sont conservés, les anciennes pistes module et leurs matériaux orphelins sont retirés.
- La durée contrôlée provient désormais du fichier audio réel côté serveur, le nombre de cues doit égaler le nombre de mots du texte, et les nombres non sûrs sont neutralisés avant écriture.
- Le SRT convertit les microsecondes en millisecondes avec arrondi monotone (jamais de chevauchement), et les anciens projets Studio ne possédant que `comparison.capcutDraftId` peuvent être remplacés sans perdre leur liaison.
- Correction d’un défaut de reprise : `narration.txt` est supprimé après la génération pour limiter la rétention, mais le nettoyage généré avait encore besoin du nombre de mots ; l’audit minimal `textAudit` (compteurs + empreinte) est maintenant conservé dans `word-cues.json`, avec repli contrôlé pour les anciens jobs.
- Le shell Studio remplace la liaison par la nouvelle copie uniquement après contrôle de son titre et de son unicité.

## Prévention

Ne jamais modifier le projet CapCut source. Refuser l’opération si CapCut est ouvert, si le titre Studio/CapCut diffère, si les cues se chevauchent ou si une cadence non normale rend les timecodes invalides. Réutiliser le même `operationId` lors d’une reprise ; deux requêtes avec une empreinte identique sont coalescées ; supprimer toute copie partielle dont l’audit timeline ou métadonnées échoue.

## Validation

- `edge-tts-word-sync.py` a généré un audio local et 5 cues sur « Bonjour ceci est un test ».
- Serveur local sur port de test : génération HTTP 200, audit 5 cues, téléchargement SRT HTTP 200.
- Nettoyage HTTP 200, durée conservée à 0 ms d’écart, SRT nettoyé HTTP 200.
- Test d’intégration après redémarrage du serveur `8789` : génération « Bonjour ceci est un test » HTTP 200 (5 cues), nettoyage généré HTTP 200 (5 cues réutilisés), `narration.txt` absent après réponse et `word-cues.json.textAudit.wordCount = 5`.
- `node --check` Python/JS, `pnpm build`, `pnpm typecheck` et `pnpm lint` réussis après l’audit approfondi.
- Les contrats ciblés synchronisation/cues/SRT/voix passent à 19/19 après le contrôle de reprise TTS → nettoyage, avec couverture de l’inscription metadata idempotente, des dialectes CapCut, de la durée trop courte, du nettoyage des anciennes pistes, de la séquence de cues côté client et de l’arrondi SRT.
- La dernière suite complète (`node --experimental-strip-types --test tests/*.test.mjs tests/*.test.ts`, après build) a validé 223/225 tests ; les deux tests d’intégration de création/clone CapCut ont été refusés par le garde-fou attendu parce que le processus CapCut était ouvert sur la machine. Aucun échec applicatif n’a été observé dans les tests ciblés.

## Limites / risques

L’ajout automatique CapCut reste conditionné à la fermeture de CapCut et à un projet Studio déjà lié par titre exact. L’idempotence est conservée pendant la vie du serveur local ; après redémarrage, il faut relancer un préflight et contrôler le résultat. Les cues proviennent de la prosodie Edge TTS ; elles ne remplacent pas une relecture humaine des mots affichés. Un audio importé arbitraire sans cues n’est pas aligné automatiquement. Aucun service payant ni installation npm n’est utilisé.
