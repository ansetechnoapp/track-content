# Délai Whisper dans le classement natif des paroles — 5 novembre 2026

## Incident observé

La capture du Studio montre `whisper-cli.exe a dépassé le délai maximal de 900 secondes` pendant **Paroles et transcription → Analyser la vidéo sélectionnée**. La source visible dans la bibliothèque dure 1 268,692 s et le montage 22:26, mais la sélection exacte n’est pas persistée.

La recherche en lecture seule dans les journaux Desktop, `operations` SQLite, `artifacts/composition-speech`, les runs agents, les snapshots et les sorties texte n’a retrouvé aucun reçu d’analyse, UUID, argument ou horodatage. C’est cohérent avec le `finally` du runner qui supprime le dossier d’opération lorsqu’aucun rapport n’a été créé. Le message de la capture prouve que la limite configurée a expiré; sans `startedAt`/`completedAt`, ne pas annoncer un temps réel mesuré ni conclure que le moteur était bloqué.

## Cause et correction

Le runner utilisait une limite fixe de 15 minutes pour toutes ses commandes. C’était trop court pour une transcription Whisper d’un clip d’environ 21 minutes. Seul l’appel Whisper utilise maintenant un budget adapté : quatre fois la durée audio analysée plus cinq minutes, avec la limite de commande normale comme minimum et un plafond par défaut de quatre heures. `TRACK_WHISPER_TIMEOUT_MS` peut fixer une limite directe et `TRACK_WHISPER_TIMEOUT_MAX_MS` ajuste le plafond. Les autres commandes gardent `TRACK_SPEECH_TIMEOUT_MS`.

Le runner indique maintenant en sortie de progression la durée audio et le budget Whisper, puis la durée écoulée à la réussite ou à l’échec. L’erreur affichée dans l’Inspecteur précise le budget et le temps écoulé. Pour 1 268,692 s, le budget calculé est 5 374 768 ms, soit environ 90 minutes.

## Validation et limites

- `pnpm exec node --test tests/speech-composition-analysis.test.mjs tests/speech-detection.test.mjs` : 18 réussis, 0 échec. Le calcul est vérifié sur 60 s, 1 268,692 s, un override et la limite haute.
- Le binaire `whisper-cli.exe --help` répond et charge le backend CPU local. Le code passe deux threads au moteur.
- Aucun rush parlé n’a été relancé; un test complet du rush de 21 minutes est une opération longue et les traces anciennes ne contiennent pas les options ni la plage exacte.
- La fenêtre Desktop courante est une build debug dont le `distribution_root` est le dépôt. Elle relit le runner JavaScript à chaque analyse; aucun rebuild Rust n’est nécessaire pour ce correctif.
