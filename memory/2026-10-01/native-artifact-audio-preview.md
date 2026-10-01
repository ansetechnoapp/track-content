# Préécoute audio intégrée aux artefacts Desktop

## Contexte

Le 1 octobre 2026, le centre Opérations et résultats permettait d’ouvrir les artefacts audio dans l’application Windows associée, tandis que les aperçus vidéo et image pouvaient déjà être consultés dans Track Content Desktop.

## Cause confirmée

Le panneau d’artefacts ne proposait aucun lecteur audio intégré. Les artefacts pouvaient être reconnus à partir de leur type, MIME ou extension, mais aucun flux de préécoute n’était relié à cette action.

## Résolution

- Ajout de `src/audio_preview.rs` et d’un bouton de préécoute pour les artefacts audio depuis Opérations et résultats.
- Vérification de l’empreinte SHA-256 enregistrée avant conversion. La source est plafonnée à 200 Mio.
- Conversion FFmpeg vers WAV PCM stéréo 44,1 kHz, limitée à 300 secondes et 64 Mio.
- Lecture dans la fenêtre Desktop par les commandes Windows MCI : lecture, pause, reprise, arrêt et déplacement par position.
- Suppression du WAV temporaire au changement ou à la fermeture de l’aperçu; la source d’artefact n’est jamais modifiée.
- Un raccord ultérieur permet d’écouter séquentiellement, depuis le workspace Audacity, les sorties audio de `audacity.run-files`; il réutilise ce lecteur et vérifie l’empreinte du fichier. La comparaison simultanée A/B reste absente; voir [`native-audacity-sequential-listening.md`](./native-audacity-sequential-listening.md).

## Prévention

Limiter le lecteur aux références d’artefacts locales résolues et empreintées; convertir dans un cache temporaire borné. Garder les commandes avancées et l’écoute comparative dans la liste des écarts tant qu’elles ne sont pas disponibles dans leurs modules.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 90 tests réussis, 0 échec, 1 test ignoré après le raccord du workspace.
- Le test audio vérifie l’acceptation d’un en-tête RIFF/WAVE minimal et le rejet d’un fichier qui n’est pas un WAV.
- Le test runtime du paquet reconstruit passe avec code 0 dans `LOCALAPPDATA` temporaire; CLI 18/2, 76 scripts, fixture CapCut, stickman décodé, HyperFrames sans réseau et données préservées à la désinstallation.
- Paquet courant : 680 482 094 octets, SHA-256 `1F99ACE930E2B6742D27A69AF6A628DBE6D7B3741F9700BAD22F45F98C1052A7`; 7-Zip valide 47 581 fichiers et 4 295 dossiers. Binaire empaqueté SHA-256 `853594BF35C8DEB95CFB57694B5BAE07548355A2F056D8BBDCB95149342CE9BB`, identique à Release.
- Le son MCI réel et l’affichage visuel de la GUI Release n’ont pas été vérifiés.

## Limites

Le lecteur n’a pas de réglage de volume ni de comparaison A/B. Les tests compilent le code Windows, mais ne démontrent pas encore le fonctionnement audible sur un compte Windows propre. Cette amélioration ne rend pas les modules audio/voix complets et ne valide pas la parité totale de `/tools`.
