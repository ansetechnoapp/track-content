# Validation du paquet Windows Desktop 0.1.0

- **Contexte** : Track Content Desktop, 1 octobre 2026; compilation Release et installation par utilisateur depuis le paquet autonome.
- **Symptôme observé** : le premier smoke test s’est arrêté à la demande JSON du planificateur CapCut, avant les derniers contrôles d’installation.
- **Cause confirmée** : Windows PowerShell 5.1 avait écrit le JSON de fixture avec un BOM UTF-8. `serde_json::from_slice` rejetait le caractère BOM à la position initiale.
- **Résolution** : `packaging/test-runtime-package.ps1` écrit maintenant ce JSON avec `UTF8Encoding(false)` et capture aussi stderr de la CLI. Le paquet installé est disponible dans `native/track-content-desktop/dist-native-20261001/`.
- **Prévention** : écrire les fixtures JSON destinées aux parsers Rust en UTF-8 sans BOM; les tests de commandes natives doivent intégrer stderr aux diagnostics.
- **Validation** : smoke test réussi avec le dossier Release : installation isolée, CLI depuis un répertoire extérieur au dépôt, catalogue 18 modules/2 pages, 76 scripts, fixture de plan CapCut, export MP4 stickman décodé par FFmpeg, précontrôle et check HyperFrames sans réseau, puis désinstallation qui conserve les données. `tar -tf` valide l’archive, SHA-256 `8631423094A1A5656B28548D87899F3AD4B2C8C082FBF4D129785A333F502D26`. `pnpm run scripts:doctor` passe; `git diff --check` sort avec seulement les avertissements Git LF/CRLF.
- **Limites / risques** : test effectué sous le compte Windows courant dans un `LOCALAPPDATA` isolé avec `-SkipShortcut`; aucune inspection visuelle de la GUI, aucun import d’un vrai profil navigateur, aucun rendu HyperFrames réel ni essai sur une copie de brouillon réel. La parité métier totale `/tools` n’est pas validée.
