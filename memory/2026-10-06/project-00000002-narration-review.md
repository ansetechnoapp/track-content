# Narration approuvée et correction du minutage — projet 00000002

## Faits observés

- Vivienne et le profil `natural` ont été approuvés dans **À écouter et valider**. L’audio complet Edge TTS a ensuite été approuvé par l’utilisateur; le CLI `audio.voice-narration-review-status` confirme `approved` et `continue_allowed: true` pour l’artefact `voice-narration-9138c78a-6fe7-451a-bc3b-ca8c5c287c0f`.
- L’audio dure 25,97 s, fait 155 808 octets et porte le SHA-256 `5c66b33b97ebaa18d3709a16c64a0b9c5ab351aaef993399e71c38e6a53567da`. FFmpeg le décode sans erreur. La durée est sous l’estimation initiale de 30 à 45 s; l’audio approuvé est conservé sans rallonge ni nouvelle génération.
- Le texte réellement envoyé à Edge commence par « Tu attends d’avoir envie de t’entraîner ? ». Le bloc de texte approuvé de `plan.md` portait encore « Tu attends d’avoir envie pour t’entraîner ? », alors que le tableau et `production/narration-v1.txt` correspondaient à l’audio. L’utilisateur a approuvé cet audio; le bloc de texte de référence a été aligné sur ses paroles, sans modification de `users.md`.
- Les 77 cues WordBoundary s’alignent, dans le bon ordre, aux 77 tokens parlés du texte. Le SRT contient 77 entrées et chaque libellé correspond au cue Edge.
- Le registre canonique est synchronisé : 7 dossiers, Index 7, Desktop 7, SQLite 7, Studio/D1 7; 6 brouillons CapCut liés parmi les 25 inventoriés.

## Cause confirmée

- Les auditeurs comptaient `text.match(/\S+/gu)`, ce qui traitait le point d’interrogation séparé par une espace dans « t’entraîner ? » comme un 78e mot. Le service strict rejetait donc un audio dont les timecodes couvrent tous les mots parlés.
- Le plan de production avait une divergence rédactionnelle d’un mot (`pour` contre `de`) entre son bloc canonique et son tableau. L’audio validé et le texte source transmis à Edge utilisent `de`.

## Résolution appliquée

- Ajout de `tools/tts-text-audit.mjs`: le comptage conserve les tokens séparés par espaces contenant une lettre ou un chiffre Unicode, et ignore les tokens de ponctuation seuls. `generate-voice-narration.mjs`, `native-tts-runner.mjs`, `speech-removal-server.mjs`, `generate-voice-auditions.mjs` et le panneau Voix appliquent désormais la même règle.
- Les assertions de l’audio, du rapport et du SRT ont été vérifiées : source/hash conformes, 77 mots, 77 cues, 0 décalage d’ordre, 77 entrées SRT, SHA-256 MP3 inchangé.
- Le rapport local indique maintenant `word_timing_status: complete` et `text_audit.wordCount: 77`, avec la cause notée dans `audit_correction`. Le même artefact de revue a été actualisé via l’API locale contrôlée, sans créer un doublon et sans toucher à la décision approuvée; le lien de téléchargement SRT est désormais présent.
- `project/00000002/plan.md` reflète la première phrase réellement approuvée et l’état complet de la narration. Aucune piste CapCut n’a été modifiée.

## Prévention à conserver

- Pour comparer WordBoundary avec un texte Edge, ne pas compter les blocs `\S+` sans distinguer la ponctuation isolée. Réutiliser `countTtsWords`.
- Avant de publier une narration complète, comparer le texte source réellement transmis au moteur avec le bloc de texte approuvé dans le plan.
- L’approbation de la voix et celle de la narration restent deux décisions différentes; lire le statut de l’artefact exact avant de continuer.
- Garder visible la durée mesurée de 25,97 s face à la cible initiale estimée de 30–45 s.

## Validation réalisée

- `node --test tests/tts-text-audit.test.mjs tests/voice-narration-agent-contract.test.mjs tests/voice-flow-contract.test.mjs`: 13 réussis, 0 échec.
- `pnpm typecheck`, `git diff --check`, `pnpm run scripts:preflight` et `pnpm run project:registry-audit`: réussis; registre à 7 projets, aucune erreur.
- La relecture CLI après correction confirme `status: approved`, `word_timing_status: complete`, `word_timing_warning: null`.
- La fenêtre Track Content n’était pas visible dans l’inventaire CUA pendant cet audit; l’API de revue, le statut CLI, les fichiers, les empreintes et les entrées SRT ont été vérifiés. Aucune piste CapCut n’a été modifiée.
