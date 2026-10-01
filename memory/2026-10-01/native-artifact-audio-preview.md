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
- La matrice de parité et le README précisent que l’écoute comparative dans le workspace Audacity n’est pas encore raccordée.

## Prévention

Limiter le lecteur aux références d’artefacts locales résolues et empreintées; convertir dans un cache temporaire borné. Garder les commandes avancées et l’écoute comparative dans la liste des écarts tant qu’elles ne sont pas disponibles dans leurs modules.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 88 tests réussis, 0 échec, 1 test de sauvegarde D1 locale ignoré.
- Le test audio vérifie l’acceptation d’un en-tête RIFF/WAVE minimal et le rejet d’un fichier qui n’est pas un WAV.
- Paquet snapshot 0.1.0 installé dans un `LOCALAPPDATA` temporaire : smoke test code 0, CLI 18/2, 76 scripts, fixture CapCut, stickman décodé, HyperFrames sans réseau et données préservées à la désinstallation.
- Archive : 680 435 666 octets, SHA-256 `DFAF7FF108F9B87D2709E065AAC5DF45646A6A1A890E6F39834E1336D5D2FBD4`; 7-Zip valide 47 583 fichiers et 4 295 dossiers. Binaire empaqueté SHA-256 `216AD397AE48BA0372F1A3542F94C0BE2E73C3AF5B8F9547A9C0DD85FFBA45F1`.
- Aucun essai d’écoute réelle MCI ni contrôle visuel de la GUI n’a été fait. Le dépôt a reçu des modifications Rust après ce snapshot; reconstruire après stabilisation des sources avant livraison.

## Limites

Le lecteur n’a pas de réglage de volume ni de comparaison A/B. Les tests compilent le code Windows, mais ne démontrent pas encore le fonctionnement audible sur un compte Windows propre. Cette amélioration ne rend pas les modules audio/voix complets et ne valide pas la parité totale de `/tools`.
