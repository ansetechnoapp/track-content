# L7 — Revue des blocs FFI WinMM et Win32

## Contexte

Réforme qualité Rust du Desktop, le 7 octobre 2026. L’audit ciblait les appels WinMM de `audio_preview.rs` et l’appel `GetDiskFreeSpaceExW` de `comparison.rs`, avec priorité aux pointeurs, dispositions ABI, ownership, durées de vie et erreurs de nettoyage.

## Constats et causes

- Le lecteur WinMM possédait son `WAVEHDR` et son tampon PCM, mais ignorait auparavant les erreurs de `waveOutReset`, `waveOutUnprepareHeader` et `waveOutClose`. En cas d’échec de nettoyage, laisser tomber les allocations pouvait libérer une adresse encore retenue par le pilote.
- `refresh()` lisait auparavant `WAVEHDR.flags` pour détecter la fin pendant que le pilote pouvait modifier cet en-tête. Aucun protocole Rust de synchronisation ne protégeait cette lecture.
- Le contrat de taille et d’alignement du `WAVEHDR` transmis à WinMM n’était pas vérifié à la compilation.
- L’appel Win32 construisait un chemin UTF-16 terminé par NUL, mais ne rejetait pas un NUL incorporé; il perdait aussi la cause système sur échec. Microsoft demande un séparateur final pour les chemins de partage UNC.
- La relecture a trouvé un cas limite dans cette correction : un chemin UNC configuré avec `/` final était considéré comme déjà terminé, alors que `GetDiskFreeSpaceExW` demande précisément `\`.
- Lors de la fermeture de l’application, les méthodes de nettoyage des comparateurs vocal et Audacity stockaient les échecs dans leur état UI, ensuite détruit sans journalisation.
- Première compilation après l’édition UI : `E0616` parce que `app.rs` lisait directement l’erreur privée du sous-module Audacity. La cause était le contournement involontaire de la frontière de propriété du module.

## Résolution

- Chaque bloc `unsafe` touché décrit ses préconditions de pointeur, de durée de vie et de handle. Des assertions constantes contrôlent offsets et taille/alignement de `WAVEHDR`, taille de `MMTIME` et offsets de `WAVEFORMATEX`.
- `Session` garde le `Vec<u8>` et le `Box<WaveHeader>` tant que le header est préparé. La fermeture vérifie reset → unprepare → close, retente une fois et retourne les deux erreurs. Si le pilote refuse encore le nettoyage alors que le buffer reste préparé, le code conserve volontairement les allocations jusqu’à la fin du processus afin d’éviter un use-after-free; le handle peut également rester ouvert.
- La fermeture retourne maintenant un `Result` jusqu’aux propriétaires UI. Un nouveau lecteur n’est pas démarré si l’un des lecteurs précédents n’a pas pu être fermé; les deux fermetures sont néanmoins tentées. L’erreur peut être lue et masquée dans l’écran de préécoute.
- `Drop` journalise les erreurs de fermeture des lecteurs vocaux et Audacity avant la destruction de leurs états UI.
- La fin de lecture s’appuie sur `waveOutGetPosition`; le code ne lit plus `WAVEHDR.flags` pendant que WinMM peut le modifier. Le test de transport règle le volume à zéro avant chaque lecture.
- L’encodage du chemin Desktop rejette les chaînes vides et les NUL incorporés, convertit un `/` final en `\` et ajoute `\` s’il manque; l’erreur Win32 inclut `last_os_error()`. Le test vérifie NUL et UNC avec les deux formes de séparateur final sans contacter de partage réseau.
- `E0616` a été corrigé par un accesseur dans le module propriétaire, au lieu d’élargir la visibilité du champ.

## Pratiques et sources

- **Pratique générale :** une bibliothèque native peut conserver les pointeurs remis jusqu’à son accusé de libération; Rust ne peut donc libérer le buffer qu’après la réussite de la séquence de fin documentée. La politique de repli (fuite contrôlée avec erreur) est ici un choix propre au projet : elle privilégie l’absence d’use-after-free à la récupération d’une petite quantité de mémoire en situation d’échec, en sachant qu’un handle peut aussi être perdu jusqu’à l’arrêt.
- **Pratique générale :** documenter chaque bloc `unsafe` avec ses invariants exacts et tester les dispositions ABI à la compilation plutôt que de compter uniquement sur une compilation host.
- **Choix du projet :** utiliser les API WinMM existantes, sans ajouter de dépendance; fermer les lecteurs explicitement et garder leurs erreurs visibles dans l’interface native.
- Microsoft précise que `waveOutReset` rend les buffers en file au programme, que `waveOutUnprepareHeader` peut refuser un header encore joué, et que `waveOutClose` échoue si la lecture reste en file : [waveOutReset](https://learn.microsoft.com/en-us/windows/win32/api/mmeapi/nf-mmeapi-waveoutreset), [waveOutUnprepareHeader](https://learn.microsoft.com/en-us/windows/win32/api/mmeapi/nf-mmeapi-waveoutunprepareheader), [waveOutClose](https://learn.microsoft.com/en-us/windows/win32/api/mmeapi/nf-mmeapi-waveoutclose).
- Les dispositions et le polling documentés sont décrits dans [WAVEHDR](https://learn.microsoft.com/en-us/windows/win32/api/mmeapi/ns-mmeapi-wavehdr), [MMTIME et waveOutGetPosition](https://learn.microsoft.com/en-us/windows/win32/api/mmeapi/nf-mmeapi-waveoutgetposition) et [les blocs audio WinMM](https://learn.microsoft.com/en-us/windows/win32/multimedia/audio-data-blocks).
- La signature, les paramètres de sortie et la contrainte UNC sont documentés par [GetDiskFreeSpaceExW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdiskfreespaceexw).

## Validation

- `cargo check --locked --jobs 1` : réussi sous le scheduler partagé (4 096 Mio, 1 thread, verrou `cargo-target:native-track-content-desktop`). Cinq warnings `dead_code` déjà présents restent dans `dossiers.rs`, `storage.rs` et `tools_web_workspace.rs`; aucun warning nouveau.
- Suite `cargo test --locked --jobs 1 -- --test-threads=1` : 219 réussis, 0 échec, 1 ignoré (220 tests découverts). Le test Windows de transport audio a tourné avec volume explicitement muet; le test d’encodage NUL/UNC a aussi passé sur Windows.
- Après correction du `/` final, `cargo check --locked --jobs 2` a réussi; le test Windows ciblé d’encodage NUL/UNC a réussi (1/1), puis la suite complète a repassé à 219/0/1.
- `rustfmt --check --edition 2024 --config skip_children=true` sur les cinq fichiers Rust modifiés : réussi. `git diff --check` : réussi; Git signale seulement ses avertissements connus de conversion LF/CRLF.
- La revue indépendante statique n’a décelé aucun défaut FFI ou risque d’UB; elle a relevé la perte des erreurs à l’arrêt, corrigée puis confirmée comme résolue lors d’une seconde relecture. `cargo check` et la suite complète ont été relancés après ce correctif. Aucune observation de l’interface Desktop en fenêtre ni de partage UNC réel n’a été faite.

## Prévention

- Garder l’ownership des allocations préparées dans `Session`; ne pas accéder aux champs mutés par le pilote sans protocole de synchronisation explicite.
- Conserver les assertions ABI proches des déclarations FFI et les commentaires `SAFETY` à côté de chaque appel.
- Quand une fermeture est intégrée à un nouveau parcours, traiter son résultat avant de remplacer l’état ou de démarrer un autre lecteur.
- À l’arrêt de l’application, journaliser les erreurs de nettoyage dont l’interface ou l’état propriétaire va être détruit.
- Pour les API Windows, préparer le chemin et vérifier la validité de l’UTF-16 avant l’appel, puis conserver immédiatement `last_os_error()` en cas d’échec.
