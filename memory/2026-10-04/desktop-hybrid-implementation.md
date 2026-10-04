# Première tranche d’intégration Desktop hybride

Date : 4 octobre 2026

## Faits observés

- Le shell Rust/egui contient maintenant une destination `/tools` locale et partage un hôte Wry unique avec Sites. Les profils WebView Tools et Sites restent distincts.
- La session `/api/desktop/session` est limitée au mode développement loopback et confirme la présence de D1; le client contrôle protocole, route, UUID, propriétaire et mode de persistance.
- La sortie, le rechargement et le changement Tools/Sites passent par un événement applicatif fermé. La page vide les écritures documentaires Redux et n’accuse réception qu’avec stores synchronisés, sans cache/échec/conflit ni opération active.
- `tools/dev-local.mjs --desktop-managed` s’attache à un serveur existant uniquement si lock, PID, dépôt, port et session correspondent. Il ne termine pas un processus propriétaire d’un port inconnu et n’arrête que ses enfants créés.
- Les nouveaux contrôles couvrent l’origine `/tools`, le schéma de session, l’allowlist des téléchargements et l’accusé de sauvegarde. Aucun test n’a modifié de projet CapCut utilisateur.
- Le jalon visuel/quotidien et le parcours Reuse depuis la WebView ne sont pas qualifiés. Les tests de conversion utilisent des fixtures synthétiques.
- L’audit a trouvé un cas de course : un résultat de contrôle `/tools` pouvait rester dans la file après l’arrêt du superviseur et être pris pour celui d’une tentative ultérieure. Les événements portent désormais la génération de leur tentative; l’interface ignore les événements périmés et ceux d’une tentative annulée. Le test `late_session_events_are_ignored_after_cancel_or_retry` vérifie réponse ancienne, tentative annulée et réponse courante.

## Incidents, causes et corrections

### Recherche dans un chemin inexistant

Une première recherche ciblait `app/api/production`. Aucun fichier n’y existe; l’énumération de l’arbre a montré que le store réel se trouve sous `app/features/production/workspace-store.ts`. La cause était une hypothèse sur le routage plutôt qu’un chemin dérivé du dépôt. Prévention : utiliser d’abord `rg --files` pour localiser les sources réelles, puis restreindre la recherche.

### Inférence ambiguë du chemin Rust

La compilation a refusé `.into()` dans une construction de chemin de téléchargement, car le type cible n’était pas déductible dans le chaînage. La base de chemin est maintenant convertie explicitement avec `PathBuf::from`. Prévention : garder le type des chemins explicite à la frontière `OsString`/`PathBuf`.

### Appel Cargo perdu par le quoting PowerShell

Une première commande inline `node -e` est arrivée au parseur Node sans les guillemets internes et a produit `SyntaxError: Unexpected token '.'` avant le démarrage de Cargo. Ce n’était pas un défaut Rust ni un échec de test. Le relancement a utilisé un script éphémère `.mjs` dans le dépôt existant, sous le wrapper de bail, puis a supprimé ce fichier. Prévention : pour du JavaScript multiligne sous PowerShell, transmettre un here-string contrôlé ou un fichier temporaire unique dont la suppression est garantie; vérifier un marqueur de démarrage avant de rapporter un résultat de build.

### Formatage global préexistant

`cargo fmt --check` signale des blocs historiques dans le grand `src/app.rs`, sans rapport avec les changements hybrides. La cause est une divergence de format du fichier avant cette tranche; reformater tout le module aurait ajouté un large diff sans valeur. Le nouveau code, `sites.rs` concerné et les autres modules natifs ajoutés ont passé `rustfmt --check` de façon ciblée. Prévention : conserver les vérifications ciblées et traiter les anciennes divergences dans une tâche dédiée.

### Vérifications lancées en parallèle sans le scheduler

Une première série indépendante (`pnpm typecheck`, tests Node, syntaxe JavaScript et rustfmt) a été lancée en parallèle par l’agent, sans `tools/resource-scheduler.mjs`, contrairement à la règle projet. Toutes les commandes ont terminé avec succès; aucune mesure ne permet d’affirmer qu’aucune contention n’a eu lieu. Prévention : validations séquentielles ou exécutions parallèles enregistrées sous bail partagé.

### Résultat `/tools` tardif après arrêt ou nouvelle tentative

La vérification réseau envoyait `SessionReady`/`SessionFailed` sans identité de tentative. Après l’arrêt du superviseur et le démarrage d’une autre vérification, un message encore en attente pouvait être accepté comme résultat du contrôle actif et rendre accessible une session périmée. La correction ajoute une génération à chaque tentative, l’invalide à l’annulation ou à l’arrêt, puis rejette les messages dont la génération n’est plus active. Le test Rust `late_session_events_are_ignored_after_cancel_or_retry` couvre ancien, annulé et courant.

### Lien mémoire relatif trop profond

Le contrôle de références a détecté que le rapport mémoire remontait trois niveaux pour rejoindre la racine alors que deux suffisent depuis `memory/2026-10-04`. La cause était un calcul relatif fait depuis la racine du dépôt au lieu du dossier du fichier Markdown. Le lien utilise maintenant `../../native/...`; pour éviter cette erreur, résoudre les liens relativement au dossier du document, puis vérifier leur cible.

## Résolution livrée

- Écran et hôte commun Wry pour `/tools` et Sites, origine loopback fixe, profil Tools séparé, contrôle de session et D1, téléchargement borné et retour/fermeture contrôlés par une confirmation de sauvegarde.
- Route de session et helper développeur fail-closed pour les ports/applications inconnus.
- README, plan de réalisation, guide Sites, référence UI/UX et matrice de preuve alignés sur l’état du code.
- Pas de worktree, copie de dépôt, ZIP ou distribution créée.

## Validation

- `pnpm typecheck` : réussi.
- Tests Node session + Reuse : 31/31; les 28 tests Reuse couvrent contrats et fixtures synthétiques.
- Vérification syntaxique Node des deux fichiers du helper : réussie.
- `rustfmt --edition 2024 --check` ciblé sur `sites.rs`, `tools_web_workspace.rs`, `webview_host.rs` : réussi.
- `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`, sous un bail du scheduler (6 144 Mio, 2 CPU, verrou `cargo-target:native-track-content-desktop`) : 179 tests au total (178 réussis, 0 échec, 1 ignoré). Un avertissement préexistant signale deux champs inutilisés dans `motion.rs`.
- `git diff --check` : réussi.

## Limites et prochaine preuve

Le binaire n’a pas été ouvert pour inspection manuelle. Il reste à vérifier WebView2/DPI/focus, l’attachement réel aux services, le compte/propriétaire et le stockage D1, les exports depuis la fenêtre, puis le parcours Reuse avec un `draftId` exact explicitement sélectionné. Aucun projet utilisateur n’a été choisi ou modifié; la matrice H01–H15 détaillée est dans [`desktop-hybrid-validation.md`](../../native/track-content-desktop/docs/desktop-hybrid-validation.md).
