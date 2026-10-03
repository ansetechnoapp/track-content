# Validation de Sites et médias intégrés — 3 octobre 2026

## Faits observés

- Le module natif a été ajouté dans le snapshot r40 : Wry 0.57.0/WebView2 dans la fenêtre egui, profil propre à Track Content Desktop, commandes `sites` à schéma fermé, persistance SQLite, superviseur du scheduler et adaptateurs d’API média.
- Le catalogue CLI publié depuis le binaire empaqueté présente Meta AI, Google Flow, Google Vids, Pexels et Pixabay dans cet ordre. Le comptage historique demeure 18 modules. `sites runtime` retourne WebView2 disponible, version 154.0.4258.53, sans offre de téléchargement; `sites open meta-ai` retourne `waiting_for_desktop`.
- Pexels/Pixabay exposent `media.search` et `media.download`, mais nécessitent une clé enregistrée dans le Gestionnaire d’informations d’identification Windows. Aucun secret n’a été configuré et aucune requête réelle vers les APIs n’a été exécutée pendant la validation.
- Les actions génératives Meta AI/Flow/Vids restent explicitement `ready: false`; aucun compte connecté, projet Flow ou génération n’a été utilisé.

## Résolution et prévention

- Rust orchestre une seule session WebView2; les demandes agent n’acceptent ni JavaScript libre ni commande shell. Le runtime doit déjà être installé. La vue utilise un profil propre au logiciel et n’importe aucune session Chrome.
- Le catalogue reflète les capacités actuellement implémentées, sans annoncer une génération tant qu’un parcours connecté n’a pas été observé. Les réponses et fichiers d’API restent rattachés au `project_id` d’origine.
- La navigation et les téléchargements manuels intégrés sont actuellement limités par le code à HTTPS. Les téléchargements démarrés manuellement dans une page ne deviennent pas automatiquement des artefacts de projet.

## Validation réalisée

- `cargo test --locked` sur une cible temporaire isolée : 132 réussis, 0 échec, 1 test local D1 ignoré.
- `rustfmt` sur `sites.rs`, analyse syntaxique PowerShell des scripts d’assemblage et du smoke, `node --check` du superviseur et `git diff --check` passent.
- Snapshot r40 construit avec `--locked`, manifeste de 106 fichiers critiques. ZIP : 1 260 679 614 octets, SHA-256 `F2AC72A5C296BBA994F41E794D010B743C9790F5C7522808846BB95CB27A0613`; 7-Zip code 0, 50 065 fichiers, 4 715 dossiers, 3 778 481 182 octets décompressés.
- `test-runtime-package.ps1` sur le ZIP r40 : code 0. Installation temporaire, GUI/SQLite, CLI, fixtures CapCut, HyperFrames et Whisper/VAD validés; désinstallation temporaire avec données conservées. Le profil r39 de l’utilisateur n’a pas été remplacé.
- Depuis le binaire r40, les 106 empreintes critiques ont été recalculées et vérifiées; catalogue, état WebView2 et file `sites open` respectent le contrat attendu.
- Une instance de la GUI r40 a consommé une demande `sites open meta-ai` dans un profil vide isolé. Elle a créé le profil Wry/WebView2 et ses processus sur la page publique, sans connexion ni génération, puis a été fermée.

## Limites restant à valider

- La vue Wry/WebView2 a été créée, mais la page n’a pas été inspectée visuellement; aucune fixture locale n’a exercé les changements de navigation, les erreurs ou la récupération de fichiers en direct.
- Aucune API Pexels/Pixabay n’a été appelée sans une clé fournie. L’état de leurs quotas et les formats retournés en production ne sont donc pas observés.
- Les parcours connectés Meta AI, Flow et Google Vids restent à vérifier avec la session de l’utilisateur et les capacités gratuites accessibles à son compte. Ils ne sont pas opérationnels pour les agents dans ce snapshot.
