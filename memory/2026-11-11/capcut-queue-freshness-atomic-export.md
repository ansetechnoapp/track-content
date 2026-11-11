# L15c/C5 — File CapCut, fraîcheur et export sous Windows

## Contexte

Le lot C5 de la réforme Rust du Desktop suit C4. L’audit a porté sur la file I/O CapCut, les réponses des adaptateurs audit/aperçu et les exports de templates et rapports dans `native/track-content-desktop`.

## Symptômes observés et causes

- La file I/O CapCut ne plafonnait pas le nombre de travaux en attente. Un changement de projet filtrait certaines lectures queued, mais une lecture active conservait son emplacement jusqu’à son retour. Une erreur de lecture devenue périmée pouvait donc retenir la file.
- Les réponses du pont audit/aperçu réutilisaient les IDs fixes `capcut.audit` et `capcut.cut.preview`. Les reçus étaient comparés aux valeurs conservées, mais un retour d’un ancien projet pouvait encore atteindre l’interface après un changement de contexte.
- `File::create` ouvrait directement le fichier exporté et le tronquait avant de connaître le résultat de l’écriture ou de `sync_all`.

## Résolution

- La file accepte au maximum 64 opérations actives et en attente. Au changement de projet/brouillon, le slot d’une lecture périmée active est libéré et les lectures périmées en attente sont retirées; le thread déjà lancé reste détaché et peut finir son calcul, mais son retour ne peut plus être appliqué. Les mutations déjà commencées restent suivies dans leur contexte d’origine. Les réponses tardives sont rejetées par ID, projet, génération et opération.
- Le pont CapCut affecte un ID unique par audit ou aperçu. Avant les branches communes succès/erreur, le poller vérifie cet ID, la génération du contexte actif, le `projectId`, le `draftId` et le titre lié. Une réponse périmée ne modifie pas l’interface active et n’ajoute pas d’opération à l’historique de B.
- L’export écrit dans un temporaire frère ouvert avec `create_new`, puis appelle `write_all` et `sync_all`. La destination n’est remplacée qu’après leur réussite. Sous Windows, `MoveFileExW` est appelé avec `MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH`; ailleurs, le remplacement passe par `rename`. L’erreur primaire est conservée et une erreur de nettoyage du temporaire y est ajoutée.

## Méthodes retenues et sources

**Recommandations générales :** l’API Rust documente que `create_new` combine création et vérification d’existence atomiques, ce qui évite une course de type « vérifier puis créer »; `sync_all` demande la synchronisation des données et métadonnées du fichier. [Rust `OpenOptions::create_new`](https://doc.rust-lang.org/std/fs/struct.OpenOptions.html#method.create_new), [Rust `File`](https://doc.rust-lang.org/std/fs/struct.File.html). Microsoft documente le remplacement de la destination et le write-through de `MoveFileExW`; `ReplaceFileW` est une autre API de remplacement mais ses cas d’échec et flags ont des contraintes propres. [Microsoft `MoveFileExW`](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw), [Microsoft `ReplaceFileW`](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-replacefilew). Raymond Chen décrit aussi le patron temporaire puis `ReplaceFile` pour conserver la version précédente jusqu’à ce que la nouvelle soit prête. [The Old New Thing](https://devblogs.microsoft.com/oldnewthing/20190612-00/?p=102588). Rust précise que `rename` sous Windows repose sur les API Win32, et que le résultat dépend aussi de la version Windows et du système de fichiers. [Rust `std::fs::rename`](https://doc.rust-lang.org/std/fs/fn.rename.html).

**Décisions propres au projet :** le temporaire est placé dans le même dossier que la cible pour éviter un changement de volume; aucun `MOVEFILE_COPY_ALLOWED` n’est demandé. Le code conserve l’ancienne cible intacte si l’écriture ou la synchronisation du temporaire échoue. Les sources Microsoft consultées décrivent remplacement et write-through, mais ne formulent pas sur cette page une garantie formelle d’atomicité de visibilité pour tout système de fichiers; le contrat vérifié ici concerne surtout l’absence de troncature préalable et le remplacement seulement après staging réussi.

Pour les workers, abandonner un `JoinHandle` détache le thread et ne l’annule pas; l’annulation Tokio est coopérative et ne peut pas interrompre un `spawn_blocking` déjà démarré. [Rust `JoinHandle`](https://doc.rust-lang.org/std/thread/struct.JoinHandle.html), [Tokio — cancellation](https://docs.rs/tokio/latest/tokio/task/). Le projet garde donc l’ID unique et la génération comme garde de correction, même quand le travail obsolète ne peut plus être annulé. Cette séparation entre annulation du calcul et rejet du résultat est une décision de conception déduite des limites de ces API.

## Validation

- Tests `capcut_io_tests` : **10/10**, dont plafond de file, suppression des lectures obsolètes, contexte de réponse, export de reprise, et injections d’échec d’écriture et de synchronisation qui préservent l’ancien contenu.
- Tests `capcut_script_request_tests` : **2/2**, dont retours audit tardifs succès/erreur A→B et contrôle ID/génération.
- `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit via le scheduler. Il ne reste que l’avertissement `unused_mut` déjà présent dans `app/script_ui.rs`.
- `rustfmt --edition 2024 --check` sur `app/capcut_ui.rs` et `app/script_ui.rs`, et `git diff --check`, réussissent.
- La suite complète a exécuté **942 tests** : **937 réussis, 1 échec et 4 ignorés**. L’unique échec est `app::editing_studio_skills_ui::tests::built_in_skill_prompts_preserve_content_and_avoid_forced_variants` sur `gemini_tts_voice`, dans des fichiers Skills/Studio modifiés indépendamment et hors C5. Aucun fichier de cette zone n’a été changé pour faire passer artificiellement le lot.

## Limites et prévention

Le test d’échec injecte un refus avant publication; il ne simule pas une panne matérielle pendant le renommage, une perte d’alimentation ni une concurrence d’un autre processus sur la destination. Le remplacement Win32 doit être qualifié sur les systèmes de fichiers Windows réellement supportés si une garantie stricte de visibilité atomique est requise. Aucun essai de fenêtre CapCut réelle n’a été nécessaire pour ces invariants purs.

Pour les prochains travaux I/O UI, joindre chaque réponse asynchrone à un ID exact et à son contexte actif avant de traiter succès comme erreur; borner la file et retirer les lectures devenues inutiles; conserver l’identité de toute mutation déjà démarrée; préparer les fichiers dans un temporaire frère et ne publier qu’après écriture/synchronisation réussies.
