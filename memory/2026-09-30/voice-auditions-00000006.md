# Auditions vocales du projet 00000006 — 2026-09-30

## Contexte

Le dossier `project/00000006` ne contient encore aucun média CapCut. À la demande de l’utilisateur, les premières sorties audibles doivent venir des textes déjà présents dans la timeline. Le brouillon contient 21 442 caractères; la narration complète reste derrière l’écoute et la correction des erreurs de transcription.

Le 2026-09-30, l’utilisateur a précisé que Edge TTS doit être utilisé par défaut et que Kokoro ne doit être utilisé que sur demande explicite ou après permission. Cette instruction remplace le choix de Kokoro précédemment consigné pour les prochaines générations; les fichiers déjà produits restent un historique.

## Symptômes observés

- La première exécution de `audio.voice-audition` réservait `heavy-render` côté orchestrateur, alors que le serveur TTS demande ce verrou pour sa propre synthèse. L’exécution a attendu jusqu’à l’expiration du service.
- Après déblocage du verrou, le TTS strict a rejeté l’ouverture : 42 événements `WordBoundary` au lieu des 44 mots séparés par des espaces.
- Le serveur TTS a ensuite produit un MP3 Rémy valide, mais le serveur local d’artefacts sur 8788 était arrêté; le script a échoué à enregistrer ce MP3 dans le centre `/tools`.
- Une requête Edge TTS ultérieure a échoué pendant la connexion réseau d’`aiohttp`. La trace ne permet pas d’affirmer la cause externe précise.

## Cause confirmée et résolution

- La tâche d’audition a été classée `write` avec un bail léger et le verrou `voice-tts`; le serveur TTS garde son bail de rendu `heavy-render` / `capcut-write`. Les deux ne se bloquent plus mutuellement.
- Le TTS accepte maintenant `purpose: "voice-audition"` pour tolérer un nombre de timecodes inférieur ou supérieur pendant une audition seulement. Le parcours normal garde le contrôle strict. Le résultat Rémy porte `partial-audition-only` et n’est pas destiné à la timeline.
- Le service 8788 `video-render-server.mjs` a été redémarré après vérification qu’aucune connexion n’était active. Trois artefacts audio sont enregistrés sous le propriétaire local de développement et le projet Studio 00000006.
- Kokoro local `ff_siwis` a produit deux fichiers depuis les extraits du projet à vitesse 1,15 et pause 0,12 : ouverture 8,141 s; passage chiffré 16,248 s. Rémy a produit l’aperçu d’ouverture; Vivienne et Henri n’ont pas encore été produits.

## Prévention

- Un script orchestrateur qui appelle un serveur local propriétaire de son propre bail ne doit pas conserver le verrou exclusif de ce serveur.
- Les aperçus audio sans alignement mot par mot doivent porter un état explicite d’audition et ne pas être présentés comme prêts pour CapCut. Les générations TTS normales restent strictes.
- Vérifier que 8788 est disponible avant de produire plusieurs résultats récupérables; après une interruption, séparer l’état du rendu de l’état de l’enregistrement d’artefact.
- Avant une nouvelle audition, interroger le health TTS et confirmer `supportsAuditionPartialTiming`, puis lire l’index d’artefacts du projet sur 8788. Ces deux contrôles doivent réussir avant toute synthèse; l’ordonnanceur doit aussi confirmer que l’orchestrateur ne garde pas un verrou demandé par le service enfant.
- Pour annoncer le temps passé, calculer `completedAt - startedAt` depuis l’historique du gestionnaire et préciser les horodatages. Si l’historique ne contient pas le début de toute la tâche, ne pas présenter la durée d’un sous-ensemble comme durée totale.
- Edge TTS est le moteur par défaut. Une erreur de connexion peut déclencher une seule nouvelle tentative Edge avant réception de l’audio; après un second échec ou un échec en cours de flux, arrêter et signaler le blocage. Ne jamais basculer vers Kokoro sans demande explicite de l’utilisateur ou permission explicite obtenue au préalable.
- L’entrée Kokoro du registre et le script Python exigent maintenant de préciser la source d’autorisation. Ce champ est une garde contre un oubli; l’agent doit quand même vérifier la demande ou permission réelle dans la conversation.

## Validation et limites

- Le gestionnaire a terminé avec succès deux tâches `audio.kokoro-fr`; les durées sont celles rapportées par le générateur.
- L’API interne des artefacts renvoie les trois lecteurs avec leurs chemins audio publics; l’interface `/tools` peut les lire, copier le texte source et télécharger les fichiers.
- Aucun projet CapCut n’a été écrit. Aucun choix final de voix ni correction de transcription n’a été validé par l’utilisateur.
- Le précontrôle TTS/artefacts, la vérification de l’identité Edge dans le health et le résultat, la nouvelle tentative Edge limitée et le champ obligatoire d’autorisation Kokoro sont documentés; le code ajouté pour Edge/Kokoro n’a pas été exécuté ni validé par une production dans cette mise à jour.
- Le health du service actuellement lancé sur 8789 confirme `edge-tts`, mais n’annonce pas les nouvelles capacités `supportsAuditionPartialTiming` et `supportsEngineIdentity`; le nouveau parcours refusera toute synthèse jusqu’au rechargement du service. L’arrêt contrôlé du processus a été rejeté par la couche d’exécution comme bloqué par sa politique; aucune synthèse ni écriture CapCut n’a été faite.
