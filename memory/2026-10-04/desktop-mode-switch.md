# Bascule sessionnelle Atelier natif / Outils web

## Contexte

Le 4 octobre 2026, ajout d’un sélecteur direct entre l’atelier Rust natif et `/tools` intégré dans Track Content Desktop. La destination « Sites et médias » reste séparée.

## Symptôme observé

Avant cette tranche, `/tools` était une entrée de navigation latérale. L’utilisateur devait changer d’écran dans le shell au lieu d’avoir un contrôle toujours visible pour revenir facilement entre les deux interfaces.

## Cause confirmée

`Screen::Tools` existait comme écran, mais le shell ne retenait pas le dernier écran natif pour un retour direct. La garde de fin d’`update` lançait le contrôle de sauvegarde, mais laissait aussi la navigation initiée pendant cette trame changer de destination avant que le reçu soit traité.

Dans le shell web, l’événement de fermeture pouvait aussi traiter comme file vide un état Tools dont la lecture localStorage n’était pas encore confirmée ou avait échoué. Un compteur d’opérations nul ne prouvait donc pas que l’état local était fiable.

## Résolution

- Ajout d’un sélecteur toujours visible « Atelier natif / Outils web » à la barre supérieure native.
- Le dernier écran natif est retenu en mémoire pendant la session. Le bouton natif y revient après le reçu Tools; Sites reste une destination distincte. Le mode et l’écran ne sont pas persistés au redémarrage.
- Une sortie Tools attend le résultat du protocole de cycle de vie. Un reçu positif autorise le remplacement; un échec ou une page non prête laisse Tools au premier plan. L’absence de WebView est le seul chemin de masquage immédiat.
- La fermeture est retenue tant qu’une WebView Tools montée n’a pas confirmé son état.
- Le correctif React coordonné bloque `saved` tant que les opérations locales de lecture/écriture/suppression sont en attente ou en échec, que l’état n’est pas hydraté, ou qu’un run est actif. Avant `saved`, le shell relit le store Redux courant, l’état d’hydratation, le reçu local et les runs.
- Les données gardent leurs autorités actuelles SQLite, D1, IndexedDB et profil WebView; cette navigation ne crée pas de liaison ni de synchronisation croisée.

## Prévention

- Le bouton « Atelier natif » doit continuer à passer par l’accusé Tools dès qu’une vue est montée.
- Un résultat « vide » n’est fiable qu’après une lecture locale réussie et une hydratation confirmée.
- Toute extension de navigation persistée après redémarrage exige une décision séparée et un stockage de préférences UI explicite.
- Avant de reconstruire un exécutable Windows, vérifier qu’aucun processus ne l’a ouvert; ne pas terminer un processus existant uniquement pour libérer le fichier.

## Audit et correction d’un cas d’erreur

### Faits observés et cause

Le parcours de bascule retenait correctement l’écran Tools si une WebView existait mais n’avait pas encore envoyé `PageLoadEvent::Finished`. La fermeture était aussi bloquée. Cependant, le bouton de rechargement normal exigeait déjà `page_loaded == true`; une panne de navigation avant l’événement pouvait laisser l’utilisateur sans reprise. L’audit a aussi confirmé que `PageLoadEvent::Finished` signifie seulement que le document a fini de charger : une erreur de route ou un bundle React qui ne monte pas peut ne jamais installer le gestionnaire de cycle de vie.

### Résolution appliquée

L’écran Tools expose « Réessayer le chargement… » si le document ne finit pas de charger, et « Récupérer /tools… » lorsqu’une requête de cycle de vie expire sans reçu applicatif, que l’envoi via `evaluate_script` échoue, ou que le `reload()` WebView2 échoue après un reçu de sauvegarde. Un accusé `cached` ou `failed` reste un refus et ne déclenche pas la reprise. La confirmation avertit que les changements gardés seulement en mémoire peuvent être perdus. La reprise détruit puis recrée la WebView avec le même profil Tools persistant; elle réexécute le contrôle de session si celui-ci n’est plus prêt. La bascule reste retenue jusqu’au reçu valide du shell web.

### Prévention conservée

Ne pas confondre la fin de chargement du document avec la disponibilité du shell React. Ne pas convertir l’absence de reçu en autorisation de masquer ou fermer Tools. Toute récupération qui détruit la WebView doit rester une action explicite, conserver le profil persistant, signaler l’incertitude sur l’état en mémoire, et passer par la même vérification de session et le même reçu avant la bascule.

### Validation

Revue statique des gardes de chargement et de reçu, de la recréation `EmbeddedWebViewHost::suspend`/`open`, de la réutilisation du `WebContext` et du chemin de vérification de session. Après ce correctif, `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit sous le scheduler (4 096 Mio estimés, 2 threads, verrou `cargo-target:native-track-content-desktop`) et `rustfmt --edition 2024 --check native/track-content-desktop/src/tools_web_workspace.rs` réussit. Deux tests Rust couvrent maintenant le choix de l’écran natif et la disponibilité de la reprise; ils ne simulent pas egui ni WebView2. L’essai dans la fenêtre Windows reste à enregistrer séparément.

## Validation

- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` a réussi sous le scheduler partagé, avec une estimation de 4 096 Mio, 2 threads et le verrou `cargo-target:native-track-content-desktop`.
- Après l’ajout de la reprise d’erreur, le même `cargo check` et le contrôle rustfmt ciblé de `tools_web_workspace.rs` ont réussi sous les mêmes contraintes.
- `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2` a réussi sous le scheduler partagé (6 144 Mio, 2 threads, même verrou) : 181 tests au total (180 réussis, 0 échec, 1 ignoré). Les deux nouveaux tests couvrent seulement les helpers purs du sélecteur et de la reprise.
- `cargo build --locked --jobs 2` n’a pas pu remplacer `target/debug/track-content-desktop.exe`. L’inspection a confirmé que ce même chemin était ouvert par le processus Windows PID 21456; le processus n’a pas été arrêté.
- `rustfmt --edition 2024 --check` réussit pour `tools_web_workspace.rs`. Le contrôle global de `app.rs` échoue sur des écarts Motion déjà présents vers la ligne 24 522; ces lignes n’ont pas changé par rapport à HEAD et le fichier n’a pas été reformaté globalement.
- Pour le correctif React coordonné, le contrôle local des tests lifecycle et de sélection Audacity a réussi (8/8), avec `pnpm typecheck` et ESLint ciblé. Le cas d’un statut inconnu décrit ci-dessous a été ajouté après le test initial de 5/5.
- Aucun test egui/WebView2 n’a été ajouté ou exécuté. La fenêtre Windows et le comportement visuel du sélecteur restent à vérifier. Aucun projet ou brouillon utilisateur n’a été modifié.

## Audit complémentaire — Statut d’opération outil inconnu

### Faits observés et cause

La garde de bascule comptait seulement `queued` et `running` comme actifs. L’hydratation du stockage local acceptait tout statut de type chaîne pour les exécutions; une valeur future ou corrompue telle que `waiting-for-recovery` pouvait donc être prise pour une file inactive.

### Résolution appliquée

`desktopLifecycleToolsBlock` reçoit maintenant les statuts persistés et refuse la confirmation `saved` si l’un d’eux n’appartient pas à l’ensemble connu (`queued`, `running`, `completed`, `failed`, `cancelled`). Le message indique que la file doit être vérifiée, et le contrôle est répété sur l’état Redux le plus récent avant l’envoi du reçu.

### Prévention conservée

Ne pas interpréter une valeur inconnue de l’état persistant comme une opération terminée. Toute nouvelle valeur de statut doit mettre à jour le contrat et la garde avant de pouvoir autoriser une fermeture ou une bascule.

### Validation

Un test couvre un statut connu terminé combiné à un statut inconnu; la file est bien bloquée. Tests lifecycle et sélection Audacity : 8/8; `pnpm typecheck` et ESLint ciblé passent. Deux tentatives d’édition ont été rejetées par `apply_patch` parce que le contexte copié ne correspondait pas au fichier réel (variable du test et paragraphe mémoire). Les blocs exacts ont été relus avant les patches corrigés; aucune tentative rejetée n’a modifié les fichiers. Prévention : relire le bloc réel et ses identifiants juste avant une édition ciblée.

## Limites

Le dernier écran natif est conservé seulement pendant la session. Après redémarrage, l’application reprend sa destination native par défaut; cela ne change pas la persistance des données métier sous leurs autorités existantes. Le processus Desktop encore ouvert utilise l’exécutable antérieur; le nouveau rendu de fenêtre reste à vérifier après un rebuild possible.
