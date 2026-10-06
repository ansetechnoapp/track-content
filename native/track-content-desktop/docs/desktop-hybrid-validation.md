# Validation de la première tranche Desktop hybride

Date : **4 octobre 2026**. Périmètre retenu : usage hybride quotidien avec `/tools` local intégré, atelier Rust conservé, et parcours Reuse ciblé; parité native complète et distribution reportées.

## Résultat

La première tranche et la correction de séparation visuelle sont présentes dans les sources. Après l’audit des états d’erreur, `cargo check` et `cargo build` passent sous le scheduler partagé; ils signalent quatre avertissements `dead_code` dans `app.rs`, `dossiers.rs`, `motion.rs` et `storage.rs`. Le contrôle rustfmt ciblé de `tools_web_workspace.rs` et `git diff --check` passent. Les tests existants des contrats de session, des gardes de navigation/téléchargement, de la sauvegarde des brouillons et de Reuse sont documentés ci-dessous; ils n’ont pas été relancés pendant ces audits UI.

Le jalon quotidien **n’est pas encore accepté** : le binaire a été lancé dans une fenêtre Windows, mais le rendu du sélecteur, l’accusé de sauvegarde en bascule, l’affichage WebView2, les téléchargements et le parcours Reuse n’ont pas été vérifiés visuellement. La route de session et D1 ont été contrôlées séparément par API. Aucun brouillon CapCut utilisateur n’a été sélectionné ou modifié. Une compilation et des tests unitaires ne remplacent pas ce contrôle.

## Addendum — largeur du terminal bas (6 octobre 2026)

La capture utilisateur montrait que le terminal bas s’étendait sous le panneau contextuel droit. La cause est l’ordre des panneaux egui : le `TopBottomPanel` était déclaré avant le `SidePanel` droit, donc il réservait une bande horizontale sur toute la largeur disponible. Le rendu réserve désormais le panneau droit d’abord, puis le terminal bas; son rectangle se limite à l’espace central compris entre les panneaux latéraux. Le `CentralPanel` reste rendu en dernier.

Contrôle effectué : inspection du code appelant et de la règle egui selon laquelle les panneaux sont imbriqués dans leur ordre de déclaration. Aucun test, formatage, compilation ni essai de fenêtre n’a été exécuté après ce changement; la correction visuelle reste à confirmer dans le binaire reconstruit.

## Addendum — terminal intégré transversal (4 octobre 2026)

Le shell egui contient un panneau terminal transversal, ouvrable/masquable avec `Ctrl+J`, le bouton supérieur ou le menu Affichage. Il peut être placé en bas ou à droite; masquer le panneau conserve le processus. Le backend `portable-pty` donne un ConPTY à PowerShell sous Windows. `vt100` rend la grille, les couleurs ANSI, le curseur et l’historique; les frappes, caractères UTF-8, commandes de contrôle, collage et redimensionnements sont transmis au PTY. Les requêtes usuelles d’état, de position du curseur, de capacités et de taille VT reçoivent une réponse. Une session arrêtée reste arrêtée jusqu’à une action explicite; l’arrêt termine l’arbre de processus Windows. L’entrée terminal n’est exposée ni au protocole agent ni à la WebView.

`cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe sous le bail du scheduler partagé (4 096 Mio estimés, 2 threads, verrou `cargo-target:native-track-content-desktop`). Aucun test automatisé du cycle de vie terminal n’a été exécuté. La fenêtre Windows n’a pas été ouverte : l’agencement dans les trois destinations, les dimensions en bas/à droite, le focus et les scénarios clavier/shell restent à observer. L’émulateur couvre le VT standard, mais pas toutes les extensions modernes; les événements souris et la sélection/copie de cellules restent à intégrer.

## Addendum — disposition native des panneaux gauche, droite et bas (4 octobre 2026)

L’atelier expose maintenant la visibilité de la navigation textuelle gauche, du contexte droit et du terminal. Le terminal reste l’unique contenu dockable en bas ou à droite; en mode droit, il partage un hôte à onglets avec le contexte. Le panneau contextuel est en lecture seule. SQLite conserve les préférences versionnées; l’affichage restaure un terminal inactif sans lancer PowerShell. Les contrôles `Ctrl+J` et de barre ne font que masquer/afficher; **Démarrer** lance la session.

L’audit a trouvé et corrigé trois erreurs de largeur : après repli du contexte, son espace n’était pas libéré avant de masquer la navigation; un hôte partagé pouvait suivre la largeur du contexte plutôt que celle du terminal droit; le calcul réservait 76 points de rail dans `/tools`, où le rail n’est pas rendu. Les préférences de largeur ont aussi des identifiants egui distincts pour les modes contexte seul, terminal seul et hôte partagé.

Validation source : les quatre tests ciblés `layout::tests` passent (4/4), dont un essai à la largeur minimale Windows de 980 points; `rustfmt --check` ciblé passe et `cargo check --locked` passe sans avertissement sous le scheduler partagé (4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`). Les autres tests du binaire n’ont pas été exécutés. La fenêtre Windows n’a pas été ouverte; les tailles, DPI, focus et bornes WebView2 réelles restent à vérifier.

## État par lot

| Lot | État de la source | Preuve actuelle | Reste nécessaire |
|---|---|---|---|
| L0 — baseline quotidienne | Partiel | Parcours et contraintes consignés dans le plan | Capturer l’empreinte/révision, l’instance web, le propriétaire, D1, les ports et le projet exact d’un run réel |
| L1 — écran, sélecteur et hôte WebView | Source finale compilée et binaire Debug lancé (PID 39592); quatre avertissements `dead_code` préexistants. Rustfmt ciblé et diff check passent. | Aucune suite ne valide l’agencement egui modifié ici; le titre de fenêtre a été confirmé, sans inspection visuelle de l’agencement | Vérifier le focus, le DPI, l’affichage réel de WebView2 et le flux complet de session |
| L2 — services locaux | Partiel | Helper attache une instance Vinext compatible, refuse un port inconnu et ne ferme que ses processus; tests de protocole | Ouvrir depuis la fenêtre, observer démarrage/attachement, processus détenus et mode dégradé réel |
| L3 — session et persistance | Partiel | Route locale exige le mode développement et `SELECT 1` D1; tests acceptent/refusent les contrats; le shell web vide ses thunks avant la transition | Vérifier compte, propriétaire, projet conservé, sauvegarde D1/cache, copie et téléchargements depuis WebView2 |
| L4 — liaison métier Desktop/web | Non livré | Aucune liaison créée par ce code de navigation | Un futur flux lié doit revérifier `projectId`, propriétaire, titre et `draftId` avant écriture |
| L5 — Reuse | Moteur/contrats vérifiés sur fixtures; parcours intégré non qualifié | 28 tests ciblés Reuse passent parmi les tests Node décrits ci-dessous | Ouvrir `/tools`, exécuter le précontrôle puis un cas exact approuvé, consulter/télécharger le rapport, rejouer l’idempotence et reprendre après redémarrage |
| L6 — parité native | Reporté | Hors du jalon retenu | Prioriser ensuite les améliorations par usage observé |
| L7 — distribution | Reporté | Aucune archive créée pour cette intégration | Étude seulement si la distribution est demandée |

## Scénarios H01–H17

Chaque scénario distingue ce que le code prévoit, ce que les tests automatisés couvrent et ce qui a été observé en fenêtre. « Non vérifié » signifie qu’aucune preuve n’a été collectée pour cette colonne.

| ID et scénario | Code présent | Tests automatisés | Essai fenêtre |
|---|---|---|---|
| H01 — WebView2 absent | La création de WebView vérifie le runtime et remonte l’erreur à l’écran natif; l’installation automatique n’est pas tentée. | Non testé avec WebView2 absent. | Non vérifié. |
| H02 — Tools/Sites, focus et DPI | Un seul hôte WebView actif et deux profils persistants séparés; le journal réserve son espace avant le calcul WebView, et la modale de reprise masque la vue. | Test ciblé du parseur diagnostics 1/1; builds Cargo normal et `gui-diagnostics`; deux captures eframe 1280 × 820, manifestes fixture inchangée et aucun plan. | Captures egui synthétiques relues; WebView2 active, focus et DPI non exercés. |
| H03 — navigation externe, `/studio`, popup | Allowlist d’origine/route Tools; les nouvelles fenêtres sont refusées. | Tests Rust du parcours Tools fixé à loopback `/tools`; aucun test de popup WebView en exécution. | Non vérifié. |
| H04 — double démarrage et port tiers | Lock, PID, dépôt, port et session sont vérifiés; le helper refuse un port inconnu sans arrêter son propriétaire. | Tests de contrat de session (3/3); pas de test de processus/service double en E2E. | Non vérifié. |
| H05 — runtimes Release depuis le dépôt | Le lancement utilise le runtime du dépôt s’il est présent; aucun nouveau résolveur Release n’est livré par cette tranche. | Compilation Debug et suite Rust; aucun test du binaire Release depuis le dépôt. | Non vérifié. |
| H06 — service métier absent | Le helper autorise le shell en mode dégradé quand un service facultatif est absent ou inconnu. | Vérification syntaxique de `dev-local.mjs`; aucune panne de service injectée. | Non vérifié. |
| H07 — propriétaire D1 ou projet absent | La route exige D1 local prêt et un propriétaire non vide; l’interface ne choisit ni ne crée un projet par défaut. | Tests de protocole rejettent D1 non durable, propriétaire absent ou contrat incompatible; aucun compte distinct exercé. | Non vérifié. |
| H08 — URL et session précédente | L’URL Tools est validée et le dernier chemin autorisé peut être restauré; les profils Tools/Sites restent séparés. | Test de route fixe `/tools`; aucune reprise de session WebView testée. | Non vérifié. |
| H09 — sauvegarde différée/cache/D1 indisponible | Le shell web exige hydratation confirmée, stores synchronisés, lecture Redux relue et zéro écriture en attente avant `saved`; les échecs localStorage retiennent la transition. | Tests Rust précédents couvrent `saved`/`cached`/`failed` et attente; 5 tests web ciblés rapportés pour hydratation/lecture/écriture, sans injection D1/cache. | Non vérifié dans la WebView. |
| H10 — copie et téléchargements | Noms/extension sont allowlistés et les fichiers vont au dossier Tools; la copie reste gérée par `/tools`. | Tests Rust du chemin et des extensions; pas de test des clics HTTP, `blob:` ou annulation WebView. | Non vérifié. |
| H11 — mauvais `draftId`/révision/réponse tardive | L’IPC est fermé, lié à l’UUID courant et ne porte aucune commande métier CapCut ou de liaison. | Tests d’accusé et de contrat de route; aucun nouveau test de `draftId`, révision web/native ou réponse métier tardive. | Non vérifié. |
| H12 — écritures web/natives concurrentes | Cette tranche n’ajoute aucune synchronisation ni écriture CapCut entre les deux autorités. | Aucun test de concurrence web/native ajouté. | Non vérifié. |
| H13 — Reuse fixture et parcours utilisateur | `/tools` intégré conserve le parcours Reuse web existant; aucun déclenchement automatique au lancement Desktop. | 28 tests Reuse passent sur contrats et fixtures synthétiques, sans projet CapCut utilisateur. | Non vérifié; aucun brouillon utilisateur choisi ou modifié. |
| H14 — masquer, Sites, fermer et relancer | Les sorties Tools attendent un accusé; page intégrée non chargée ou données web non hydratées retiennent la sortie; le host garde un seul WebView actif. | Tests unitaires de l’accusé sur la tranche précédente; le nouveau chemin UI n’a pas de test dédié. | Non vérifié. |
| H15 — mesure du flux | Aucun télémètre nouveau ne mesure cette session hybride. | Aucun test de durée, CPU ou mémoire de ce parcours. | Non mesuré; aucune durée ou consommation mémoire n’est annoncée. |
| H16 — sélecteur et aller-retour | Sélecteur toujours visible; écran natif conservé en mémoire durant la session; Outils web reste affiché jusqu’au reçu fiable. La fin de chargement du document n’est pas assimilée à la disponibilité du shell React. Si aucun reçu applicatif n’arrive, l’utilisateur peut demander la recréation après avertissement; profil et données persistées sont conservés. Le mode/écran ne sont pas restaurés au redémarrage. | La suite Cargo passe avec un test du choix de l’écran natif et un test de disponibilité de la reprise. Ces helpers purs ne testent ni le rendu egui ni la vraie WebView2. | Non vérifié. |
| H17 — panneaux gauche/droite/bas et budget géométrique | Modèle versionné SQLite, hôte terminal/contexte partagé, largeur adaptative par surface et rail absent de `/tools` exclu. Visibilité indépendante du processus PowerShell. | Quatre tests `layout::tests` passent pour le repli contextuel, la largeur partagée, `/tools` et la largeur minimale; `cargo check` ciblé passe. | Non vérifié en fenêtre; focus, DPI et bounds WebView2 restent à éprouver. |

## Cas d’erreur corrigés pendant l’audit

### Séparation visuelle des deux modes

La première mise en place changeait l’écran central vers `/tools`, mais continuait à afficher les onglets, le rail, la liste des espaces de travail et le catalogue des modules natifs. Le sélecteur seul ne faisait donc pas ressentir le changement d’espace demandé.

La source affiche désormais une barre dédiée au mode Outils web avec un retour vers l’atelier; elle masque les contrôles de navigation natifs et donne toute la zone centrale à la WebView. Avant l’ouverture de `/tools`, une fiche d’attente explique l’action suivante et les détails techniques sont repliés. `cargo check` et `cargo build` passent pour la source finale; le rustfmt ciblé et le diff check passent aussi. Le premier contrôle rustfmt a détecté une mise en forme à `rect_filled`, corrigée avant le contrôle final. Les tests n’ont pas été relancés et aucune fenêtre n’a été ouverte : le rendu et les dimensions WebView2 restent à observer.

Prévention : un changement de mode principal doit établir une hiérarchie et une surface propres à la destination; ne pas simplement remplacer le contenu central tout en laissant son ancien shell visible.

### Chevauchement du journal et de la confirmation de reprise

Les captures montrent le panneau flottant « Journal du démarrage /tools » partiellement recouvert par le contenu Web intégré. Le journal était une fenêtre egui flottante, tandis que Wry affichait WebView2 comme fenêtre enfant native sur les bornes complètes de la zone de travail. La surface native recouvrait donc le panneau qui n’avait pas réservé sa place dans la mise en page.

Le journal est maintenant intégré au flux vertical avant le calcul du rectangle WebView; son historique défilant a une hauteur bornée, et ses actions de copie, d’actualisation et d’ouverture externe restent disponibles. La confirmation de reprise utilise `egui::Modal` et WebView2 devient invisible pendant l’attente de la décision; annuler la confirmation réaffiche la vue, tandis que confirmer utilise le cycle de recréation existant.

`rustfmt --edition 2024 --check native/track-content-desktop/src/tools_web_workspace.rs` et `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passent; Cargo utilise le scheduler partagé avec 4 096 Mio estimés, deux threads et le verrou natif. Aucun test automatisé ni essai visuel en fenêtre n’a été effectué. Le rendu et les transitions de visibilité restent à confirmer dans la fenêtre Windows.

L’audit complémentaire a révélé que `diagnostic_surface` connaissait `tools` et `settings`, mais que le parseur de `--gui-snapshot` et le harnais les refusaient. L’allowlist est maintenant alignée; une surface `tools-recovery` expose également le dialogue de reprise à la capture. Le bouton interne « Masquer » a été retiré, car la barre Outils conserve déjà « Fermer le journal ».

Preuves de cette correction : le filtre `gui_diagnostics::tests::diagnostic_rejects_unknown_surface_and_additional_arguments` passe 1/1; le build normal et celui avec `gui-diagnostics` passent sous bail Cargo (4 096 Mio, 2 threads, verrou natif); rustfmt ciblé, `node --check` du harnais et `git diff --check` passent. Le harnais a capturé et inspecté `tools.png` et `tools-recovery.png` en 1280 × 820. Les manifestes confirment `fixtureRevisionUnchanged: true` et `agentPlansOrHumanDecisionsCreated: false`. Les captures proviennent d’une vraie fenêtre eframe avec journal synthétique et sans session serveur ni WebView2 active; elles valident l’agencement egui et la modale, pas l’empilement d’une WebView Win32 réelle, son focus ou le DPI.

### Sévérité des messages d’état

La première carte de statut utilisait toujours un fond bleu. Elle rendait donc les erreurs de navigation, de session et de téléchargement presque identiques aux confirmations de sauvegarde ou aux étapes en cours.

Chaque résultat reçoit maintenant une sévérité explicite au point de traitement : information, succès, avertissement ou erreur. La carte adapte sa couleur, son libellé et son contraste à cette valeur; aucune sévérité n’est déduite du texte du message. Les refus attendus sont des avertissements, les pannes et réponses incohérentes sont des erreurs, et les accusés `saved` valides sont des succès.

Le premier `rustfmt --check` a détecté des lignes à reformater; `rustfmt` les a corrigées. `cargo check`, `cargo build`, le contrôle rustfmt final et `git diff --check` passent sous les baux partagés correspondants. Quatre avertissements `dead_code` préexistants restent sans lien avec cette correction. Aucun test métier n’a été relancé et l’interface n’a pas été ouverte; la distinction des couleurs reste à vérifier visuellement dans la fenêtre.

Une vérification `/tools` pouvait finir au moment où son superviseur s’arrêtait. Son événement de résultat pouvait rester dans la file et être traité plus tard comme s’il venait d’une nouvelle tentative, ce qui risquait d’autoriser l’ouverture de la WebView sur une session devenue obsolète. Chaque tentative porte maintenant une génération; les événements de génération ancienne ou d’une tentative annulée sont ignorés. Le test Rust `late_session_events_are_ignored_after_cancel_or_retry` couvre ces deux refus et l’acceptation de la tentative active.

Un second cas a été relevé dans cette revue : `PageLoadEvent::Finished` prouve la fin de chargement du document, pas l’hydratation React ni la présence du gestionnaire de cycle de vie. Une erreur de route ou un bundle qui ne monte pas pouvait donc laisser `document_load_finished` vrai, mais ne jamais répondre aux requêtes de sauvegarde; la bascule et la fermeture finissaient bloquées sans action de reprise. L’interface permet maintenant de recréer la WebView après un délai sans reçu de cycle de vie, une erreur d’envoi `evaluate_script` ou un échec du `reload()` WebView2, avec le même profil et une confirmation explicite sur la perte possible d’état uniquement en mémoire. Si la session locale n’est plus vérifiée, son contrôle est relancé. Un reçu `cached` ou `failed` reste un refus explicite et n’ouvre pas cette récupération : il doit être réparé depuis le shell web.

## Contrôles exécutés

| Contrôle | Résultat |
|---|---|
| `pnpm typecheck` | Réussi (`tsc --noEmit`). |
| `pnpm exec node --test tests/desktop-session-protocol.test.mjs tests/capcut-export-contract.test.mjs tests/capcut-caption-native-runner.test.mjs` | **31/31 réussis** : 3 de session Desktop et 28 de conversion/contrats Reuse. Fixtures synthétiques; aucune écriture dans un projet CapCut réel. |
| `pnpm exec node --check tools/dev-local.mjs` et `pnpm exec node --check tools/desktop-session-protocol.mjs` | Réussis. |
| `rustfmt --edition 2024 --check` sur `sites.rs`, `tools_web_workspace.rs`, `webview_host.rs` | Réussi. Seuls les modules/hunks concernés sont ciblés. |
| `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` | Baseline de la tranche hybride précédente, avant le sélecteur (6 144 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`) : **179 tests au total (178 réussis, 0 échec, 1 ignoré)**. |
| `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2` | Réussi après la récupération et les tests purs du sélecteur, sous bail partagé (6 144 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`) : **181 tests au total (180 réussis, 0 échec, 1 ignoré)**. |
| `rustfmt --edition 2024 --check` sur les deux fichiers Rust touchés | `tools_web_workspace.rs` passe, y compris après la correction de reprise. Le contrôle global de `app.rs` échoue sur des blocs Motion préexistants à partir d’environ la ligne 24 522; ces lignes ne figurent pas dans le diff par rapport à HEAD. Aucun formatage global n’a été appliqué. |
| `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` | Réussi avant et après la correction de reprise sous un bail du scheduler (4 096 Mio estimés, 2 threads, verrou `cargo-target:native-track-content-desktop`). Quatre avertissements de code inutilisé préexistant restent dans `app.rs`, `dossiers.rs`, `motion.rs` et `storage.rs`; aucun avertissement ne vise la bascule/récupération. |
| `cargo build --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` | Échec uniquement à l’étape de remplacement de `target/debug/track-content-desktop.exe` (`Access is denied`). L’inspection Windows montre le même exécutable ouvert par PID 21456; ce processus n’a pas été arrêté. Aucun binaire Debug courant n’a été lancé ni inspecté visuellement. |
| Garde web du cycle de vie Tools | Rapport du lot React coordonné : `tests/desktop-lifecycle.test.ts` 5/5, `pnpm typecheck`, ESLint ciblé et `git diff --check` réussis. Non rejoués ici; aucune confirmation visuelle en WebView. |
| `git diff --check HEAD --` sur les fichiers touchés par cette tranche | Réussi, sans erreur d’espacement; Git affiche seulement des avertissements de normalisation LF/CRLF. |

Le formatage global `cargo fmt --check` reste en échec sur des écarts préexistants ailleurs dans le grand `src/app.rs`, à partir d’environ la ligne 24 522. `tools_web_workspace.rs` passe son contrôle ciblé; aucune différence rustfmt n’apparaît avant le premier bloc périmé de `app.rs`. Le fichier complet n’a pas été reformaté, pour éviter un diff sans rapport avec cette intégration.

## Incidents et leçons

- Une recherche initiale visait `app/api/production`, un chemin qui n’existe pas dans ce dépôt. L’énumération des chemins avec `rg --files` a révélé l’emplacement réel `app/features/production/workspace-store.ts`. Avant de construire une recherche ciblée, repérer d’abord le chemin réel.
- Le compilateur Rust n’inférait pas le type de `.into()` dans la construction du chemin des téléchargements. Le chemin de base est maintenant construit explicitement en `PathBuf`; les conversions vers les chemins doivent garder leur type cible manifeste.
- Une première enveloppe PowerShell/Node a transmis l’expression `-e` en retirant ses guillemets et a échoué en syntaxe avant de démarrer Cargo. La compilation finale utilise un script éphémère dans le dépôt existant, sous `tools/local-process.mjs` et le scheduler; ce fichier est supprimé après exécution. Aucun dossier source n’a été copié.
- Une première série indépendante (`pnpm typecheck`, tests Node, syntaxe JavaScript et rustfmt) a été lancée en parallèle par l’agent sans `tools/resource-scheduler.mjs`, contrairement à la règle d’ordonnancement du projet. Toutes les commandes ont réussi; aucune mesure ne permet d’affirmer qu’aucune contention n’a eu lieu. Pour les prochaines validations, exécuter séquentiellement ou enregistrer le parallèle sous un bail partagé.
- Le contrôle des liens a détecté un chemin mémoire remontant d’un niveau de trop. Il a été calculé depuis la racine plutôt que depuis le dossier du rapport; le lien est corrigé puis résolu depuis son emplacement.

## Suite requise pour fermer le jalon

### Démarrage Outils web — défaut confirmé le 4 octobre

La capture utilisateur montre « Le superviseur local s’est arrêté (exit code : 1) ». L’inspection du lancement révèle une incohérence indépendante et reproductible : `tools/dev-local.mjs` transmettait `--host`, alors que le parseur Vinext installé (`node_modules/vinext/dist/cli-args.js`) reconnaît `--hostname` et ignore `--host`. La valeur retombait donc sur le défaut `localhost`. Le verrou Vinext annonçait `hostname: localhost`, le socket écoutait sur `::1`, `127.0.0.1:3100` refusait la connexion et `/api/desktop/session` renvoyait 404 sur `::1`. Desktop vérifie et ouvre exclusivement `127.0.0.1:3100`; il ne pouvait donc pas utiliser cette instance.

Le lancement Windows et non-Windows transmet désormais `--hostname 127.0.0.1`. L’arbre de la tentative précédente (Vinext → `cmd.exe` → pnpm, sous le dépôt et avec les arguments exacts de `dev-local.mjs`) a été arrêté après avoir confirmé l’absence de session Tools/D1 compatible; seuls ses processus enfants ont été fermés. Le verrou résiduel porte un PID terminé et la source Vinext reprend les verrous périmés par défaut.

La fenêtre n’a pas été relancée après la correction. Le `tools-session.log` disponible contient aussi une erreur Miniflare `fetch failed / ECONNRESET`, mais son horodatage (03:03) précède celui du verrou observé (07:20); elle ne permet pas d’attribuer cette erreur à la capture actuelle ni d’affirmer que le seul correctif `--hostname` suffit à résoudre le code de sortie 1. Pour confirmer la session, relancer le bouton et vérifier `/api/desktop/session`, D1 et l’ouverture de la WebView. Journal : `%LOCALAPPDATA%\TrackContent\Desktop\logs\tools-session.log`.

### Observabilité et relance après la seconde capture

La seconde capture affiche un état « Vérification ou démarrage des services locaux… » et une WebView encore vide. Elle ne suffit pas à conclure que le dernier clic a échoué. L’interface précédente ne donnait ni durée, ni journal lisible, ni étape de démarrage; le chemin commun pouvait aussi référencer des lignes anciennes.

Les sources créent un journal par session (`tools-session-<sessionId>.log`) dans `%LOCALAPPDATA%\TrackContent\Desktop\logs`. Il se consulte dans l’onglet **Journal** du panneau inférieur; la fixture de diagnostic ouvre cet onglet automatiquement. Dans l’usage normal, **Panneau bas → Journal** l’affiche en direct. La barre supérieure Outils web expose maintenant **Démarrer ou vérifier /tools** et **Téléchargements** près de Terminal. La première version du contrôle autorisait une seule relance; la correction documentée plus bas porte le plafond à deux et déclenche la seconde plus tôt si la connexion locale reste indisponible après la première. Le superviseur attend la fin de son enfant avant de relancer et ne ferme ni service attaché compatible, ni processus dont la propriété n’est pas démontrée.

Validation source : `node --check tools/dev-local.mjs`, `rustfmt --edition 2024 --check native/track-content-desktop/src/tools_web_workspace.rs` et `git diff --check` passent. `cargo check` avait passé sous scheduler avant des modifications concurrentes au manifeste et au module terminal. Le manifeste déclarait deux dépendances terminal absentes du lockfile; leur résolution a téléchargé les crates publiques gratuites et ajouté 13 paquets au `Cargo.lock`. Un premier build a croisé le remplacement concurrent de `src/terminal.rs` et échoué; une fois ce fichier stabilisé, le `cargo build --locked` final a réussi sous scheduler (4 096 Mio, 2 threads, verrou Cargo natif, 1 min 45 s). Une erreur d’attachement réelle a ensuite donné un diagnostic utile : le probe unique de 2,5 s refusait un PID du dépôt; plus tard, `/api/desktop/session` a répondu HTTP 200 avec `isCompatibleDesktopSession === true` et D1 prête. L’attente de compatibilité est maintenant bornée à 20 s. L’audit complémentaire et le build final sont consignés à la fin de ce rapport; le clic utilisateur et le scénario de relance restent non observés.

1. Ouvrir le binaire Windows reconstruit depuis le dépôt, utiliser **Outils web → Démarrer ou vérifier /tools**, puis choisir **Panneau bas → Journal** pour consulter les étapes et le temps écoulé.
2. Vérifier l’instance locale compatible, l’identité du propriétaire et la persistance D1; confirmer que le service s’attache sans redémarrage destructeur.
3. Dans l’interface intégrée, consulter/copier/télécharger un document puis vérifier les erreurs de téléchargement et leur destination.
4. Pour Reuse, choisir explicitement un projet CapCut exact, vérifier le précontrôle, lancer seulement l’action approuvée, contrôler le rapport, les pistes/sources, les marqueurs et l’idempotence.
5. Revenir vers le natif et Sites, fermer puis relancer; contrôler que les modifications web sauvegardées et les profils distincts survivent.
6. Mettre à jour ce rapport avec l’observation et ses limites. La conversion automatique au lancement de Desktop n’est jamais activée par ce jalon.

## Audit supplémentaire du démarrage `/tools` — 4 octobre 2026

Le verrou et le PID Vinext sont maintenant relus avant et après la vérification d’attachement; l’instance n’est pas attachée si l’identité change pendant la fenêtre d’attente. La sonde native retente une réponse de session partiellement prête uniquement lorsque son contrat statique correspond au service Track Content, puis écrit les causes de démarrage dans l’UI et le journal de cette tâche. Chaque requête HTTP et pause respecte le temps restant de 125 secondes; une éventuelle relance suit un second contrôle de même durée.

Validation : syntaxe Node, rustfmt ciblé, `git diff --check` et `cargo build --locked --jobs 2` réussis. Le build a été admis sous bail du scheduler (3 000 Mio estimés, deux threads, verrou Cargo natif), puis la fenêtre a été ouverte (PID 39592). L’API `/tools` a répondu HTTP 200 après environ 4,0 s; `/api/desktop/session` a répondu HTTP 200 en environ 0,2 s et signalait D1 prête. Une requête antérieure de cet audit a dépassé 5 s, mais les réponses suivantes ont fonctionné; la cause précise du retard reste inconnue. Aucun clic du bouton, panne injectée ou scénario réel de relance n’a été observé.

## Reprise après erreur de connexion de la sonde — 4 octobre 2026

La capture et le journal `tools-session-f621d618-63e3-4bf8-9a5f-8788f4a5b2d8.log` montrent qu’après le premier délai, Desktop a demandé une relance du serveur puis que la sonde a continué à recevoir `error sending request` sur `127.0.0.1:3100/api/desktop/session`. Le code permettait une seule relance; la dernière panne de connexion arrivait donc à l’utilisateur sans nouvelle action de récupération. Le journal ne prouve pas pourquoi le serveur relancé n’a pas écouté sur le port.

La sonde distingue maintenant les erreurs de connexion/timeout de l’indisponibilité D1 renvoyée par HTTP. Après une relance déjà effectuée, 45 secondes d’erreurs de connexion persistantes demandent une seconde relance; les contrôles expirés peuvent aussi demander une relance. Le plafond total est de deux, les relances supplémentaires restent limitées au serveur web possédé par ce superviseur, et le journal/UI affichent le numéro de tentative. Si la troisième vérification ne réussit toujours pas, Desktop garde un diagnostic final et ne redémarre plus la chaîne.

## Barre native de navigation Outils — 5 octobre 2026

Les commandes **Retour**, **Avancer** et **Recharger** de `/tools` sont maintenant dans l’en-tête natif, à côté du retour vers l’atelier; elles restent désactivées avant la création de la WebView. Le bouton **Terminal** est toujours présent dans le même en-tête et son fond bleu indique qu’il est ouvert. Le bandeau de `/tools` garde ses commandes de session, de téléchargements et de journal.

La capture diagnostique `work/desktop-tools-toolbar-audit-2026-10-05/tools.png` (1280 × 820) a été inspectée. Elle confirme l’ordre Retour, Avancer, Recharger à gauche d’Atelier natif et le bouton Terminal visible. Les trois actions sont grisées parce que la fixture isolée ne démarre aucune WebView; le cadre valide le rendu egui seulement, pas l’interaction ou WebView2 réelle. Le manifeste confirme que la révision de la fixture est inchangée et qu’aucun plan ni décision humaine n’a été créé.

Le premier test complet a échoué sur deux assertions obsolètes du catalogue Dossiers : le statut attendait encore « import local » au lieu du coordinateur canonique, et la liste manuelle des scripts reconnus omettait `project.registry-audit`. Le commentaire associé affirmait à tort que la création était suspendue. Le commentaire, la liste d’identifiants du test et l’attente du statut ont été réalignés avec le coordinateur partagé et l’audit en lecture seule.

Après correction, `cargo test --locked --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2` réussit : **188 réussis, 0 échec, 1 ignoré** (import D1 opt-in). `cargo check` et la reconstruction standard sans `gui-diagnostics` réussissent sous scheduler partagé (4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`); cinq avertissements `dead_code` sans rapport persistent. Rustfmt ciblé sur `tools_web_workspace.rs` et `git diff --check` ciblé passent. Le clic réel des commandes et l’attachement WebView2 restent non vérifiés.

## Codes de diagnostic de démarrage `/tools` — 4 octobre 2026

Les messages de démarrage et d’attachement utilisent maintenant une ligne structurée commune : `[diagnostic] {"code":"…","stage":"…","transient":true,"message":"…"}`. Les codes stables permettent de retrouver et de comparer les incidents sans interpréter une phrase libre. Le journal par session et le statut Desktop affichent aussi le code; si le superviseur s’arrête, son statut donne `SUPERVISOR_EXIT` et la dernière cause structurée connue.

Les principales familles détectées sont `LOOPBACK_CONNECTION_ERROR` / `LOOPBACK_REQUEST_TIMEOUT`, `D1_NOT_READY` / `D1_UNAVAILABLE` / `D1_PROBE_FAILED`, `SESSION_USER_UNAVAILABLE` / `SESSION_AUTH_CHECK_FAILED`, les incompatibilités `SESSION_*` / `TOOLS_ROUTE_MISMATCH`, l’attente épuisée `APP_ATTACH_TIMEOUT` / `SESSION_STARTUP_TIMEOUT`, et l’arrêt ou l’épuisement des relances `APP_PROCESS_EXITED` / `APP_RESTARTS_EXHAUSTED`. La route de session renvoie ces codes dans un corps versionné avec des messages fixes; elle ne renvoie plus le texte brut d’une exception d’authentification ou D1. Node et Rust mappent une liste connue de codes en messages contrôlés, et classent les codes inconnus comme `SESSION_HTTP_ERROR` sans exposer le corps arbitraire. Chaque entrée précise l’étape (`session-probe`, `d1-check`, `attach`, `app-runtime`, etc.) et si la situation est transitoire. Les incompatibilités fixes de protocole/service/route, l’absence d’utilisateur et le mode de persistance incompatible échouent immédiatement; les erreurs de démarrage temporaires restent soumises aux délais et plafonds de relance actuels. Les erreurs de propriété du port précisent qu’aucun processus inconnu n’a été arrêté.

Le contrat et les codes courants sont consignés dans [`memory/2026-10-04/desktop-tools-startup-diagnostic-codes.md`](../../../memory/2026-10-04/desktop-tools-startup-diagnostic-codes.md). Validation source : `pnpm exec tsc --noEmit`, `node --check tools/dev-local.mjs`, `rustfmt --edition 2024 --check native/track-content-desktop/src/tools_web_workspace.rs` et `git diff --check` ciblé sur les fichiers touchés réussissent. Le contrôle global signale une ligne vide finale préexistante dans `project/00000002/users.md`. Aucun test, build, démarrage de service ou essai de fenêtre n’a été effectué; le diagnostic structuré n’a pas encore été éprouvé par injection d’une panne.

Validation de cette correction : `node --check tools/dev-local.mjs`, `rustfmt --edition 2024 --check native/track-content-desktop/src/tools_web_workspace.rs` et `git diff --check` réussissent. Aucun test, build, lancement de service ni essai de fenêtre n’a été exécuté dans ce tour. La cause runtime de l’absence d’écoute reste inconnue; le nouveau chemin de récupération n’est pas encore éprouvé en fenêtre.

## Attente d’attachement pendant le démarrage lent — 4 octobre 2026

Le journal `tools-session-30e6aa2c-ad85-4048-9959-ffc7f75454ba.log` montre que Desktop a abandonné après 20 secondes alors que le verrou pointait vers le PID Vinext 37308 du dépôt. Pendant le premier contrôle, aucun listener ne répondait sur 3100; le processus restait vivant. Lors d’une lecture ultérieure, ce même PID possédait le listener et `/api/desktop/session` renvoyait HTTP 200 avec le protocole compatible et D1 `ready: true`. Le démarrage a donc dépassé le délai d’attachement de 20 secondes; sa lenteur interne exacte n’est pas établie.

`tools/dev-local.mjs` attend maintenant jusqu’à 125 secondes pour s’attacher à cette instance stable, sans l’arrêter. Chaque changement d’état journalise une cause limitée et sans identifiants sensibles : refus de connexion, timeout, statut HTTP, D1 non prête ou partie du contrat incompatible. En cas d’expiration, le message final conserve le PID, le dernier état et confirme qu’aucun processus n’a été arrêté; l’exception ne produit plus de stack trace Node dans le journal.

Validation : l’API locale a répondu HTTP 200 et confirmé D1 prête sur le PID du verrou 37308; le listener 3100 appartenait à ce même PID. `node --check tools/dev-local.mjs` et `git diff --check` réussissent. `pnpm exec eslint tools/dev-local.mjs` n’a rendu aucun résultat après près d’une minute; j’ai interrompu uniquement cette commande, sans diagnostic ESLint. Aucun service n’a été arrêté ou relancé.

## Onglets du panneau droit — 6 octobre 2026

Le panneau « Contexte actif » devient un hôte à onglets : « Infos projet » garde le rendu de contexte existant, « Terminal » ouvre plusieurs sessions PowerShell avec un onglet par PTY et `+` lance une nouvelle session, et « Navigateur » ouvre la vue intégrée Sites. L’ouverture d’un onglet Terminal démarre PowerShell; fermer un onglet arrête cette session, tandis que masquer le panneau conserve les sessions restantes.

Le navigateur réutilise l’unique hôte WebView2 et le profil Sites existants. Son adresse reste limitée au fournisseur choisi parmi les cinq fournisseurs déclarés; il n’ajoute ni navigateur externe ni navigation libre. Depuis `/tools`, la préparation du changement de surface existante doit réussir avant d’ouvrir Sites. La référence UX est le parcours « New tab → Terminal » de [la documentation officielle du terminal intégré](https://learn.chatgpt.com/docs/integrated-terminal) et l’ouverture d’un nouvel onglet de [la documentation officielle du navigateur intégré](https://learn.chatgpt.com/docs/browser?surface=app).

Validation source : `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` passe; `rustfmt --edition 2024 --check` passe sur `terminal.rs` et `sites.rs`. Aucun test automatisé ni essai de fenêtre/WebView2 n’a été exécuté. Le contrôle rustfmt de `app.rs` reste en échec sur du formatage préexistant hors du nouveau rendu; il n’a pas été normalisé pour éviter un diff massif sans lien. La visibilité réelle, le cycle d’arrêt des PTY après fermeture, la bascule de profils Sites/Tools et l’état navigateur restent à observer dans la fenêtre Desktop.

### Audit correctif — 6 octobre 2026

L’audit a corrigé la réservation de largeur du Navigateur quand « Infos projet » est masqué, ajouté un rafraîchissement et un message visibles pour les erreurs Sites, restauré l’invite d’ouverture après un changement de fournisseur, gardé la WebView masquée jusqu’à l’application de sa nouvelle géométrie et remis la sélection du panneau sur « Infos projet » lorsque le Terminal passe en bas. Les tests Rust passent : 189 réussis, 0 échec, 1 ignoré; `cargo check`, rustfmt ciblé et le contrôle de diff passent. Le build garde cinq avertissements `dead_code` sans lien avec ces changements. La fenêtre Desktop et WebView2 n’ont pas été vérifiées.

## Navigation par onglets de l’atelier — 6 octobre 2026

La capture de référence rendait l’onglet actif difficile à repérer : `open_tabs` ne contenait que Accueil agents, Projets et Nouvelle production, alors que le rail pouvait afficher Importer les projets, Opérations et résultats, Sites, Paramètres et les autres écrans sans créer leur onglet. Le critère visuel comparait seulement l’écran courant à ces trois valeurs; aucun onglet ne paraissait sélectionné sur Importer les projets.

Les onglets représentent maintenant les destinations ouvertes, y compris `/tools`. Les clics du rail ouvrent un onglet; les libellés de modules et de ressources remplacent le contenu de l’onglet courant. Une icône vectorielle avant chaque entrée latérale ouvre un onglet séparé. Les titres des onglets Module/Ressource reflètent la sélection, les doublons sont numérotés, et l’onglet actif a un fond, un contour et un trait bleu contrastés. La barre défile horizontalement si nécessaire et reste affichée dans le mode Tools. Les changements depuis Tools et sa fermeture attendent toujours le reçu de cycle de vie de la WebView.

`pnpm run project:registry-audit` confirme 7 identités, 7 dossiers et une parité locale synchronisée. `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit avec cinq avertissements `dead_code` préexistants, sans test lancé. Aucun essai visuel de fenêtre n’a été effectué; l’alignement, la lisibilité du nouvel indicateur actif, les raccourcis et la WebView2 restent à observer.

## Panneau utilitaire inférieur et terminal indépendant — 6 octobre 2026

La demande de l’utilisateur précise que le nouveau terminal inférieur ne remplace ni ne déplace le terminal latéral. Le code avait jusque-là un seul `terminal_workspace` partagé par le rendu bas/droit; l’ajout d’un simple onglet l’aurait donc relié au même processus. Le panneau inférieur possède maintenant son propre `terminal::Workspace`, avec des onglets PowerShell indépendants, plus les onglets **Journal**, **Ports** et **Sortie**. Masquer le panneau met seulement son terminal en retrait; `Démarrer` et `+` lancent explicitement ses sessions.

Dans la barre supérieure Outils web, **Démarrer ou vérifier /tools** et **Téléchargements** prennent la place de leurs commandes du bandeau interne. Le journal `/tools` quitte ce bandeau et s’affiche dans l’onglet inférieur **Journal**. **Panneau bas** ouvre ou masque la nouvelle zone. **Ports** lit les ports TCP à l’écoute et les ports UDP liés depuis `netstat.exe` avec des arguments fixes; **Sortie** affiche les sorties et journaux du run de script actuellement sélectionné.

État de validation : modifications source seulement. Aucun test, build, lancement de service, lecture réelle de `netstat.exe`, capture de fenêtre ou essai WebView2 n’a été exécuté dans cette intervention. L’indépendance réelle des PTY, le placement du panneau dans la fenêtre Windows, l’accès aux onglets depuis `/tools` et les valeurs des ports restent à confirmer par validation manuelle et automatisée ciblée.

### Audit correctif du panneau utilitaire — 6 octobre 2026

L’audit a trouvé deux défauts. D’abord, `open_journal` n’est appelé que par la fixture `gui-diagnostics`, mais était compilé dans la cible standard; la méthode est maintenant compilée uniquement avec cette feature. Ensuite, la première capture à 980 × 680 montrait la barre Outils chevauchant son logo, car tous les contrôles tenaient sur une seule rangée. La barre passe maintenant sur deux rangées sous 1180 points, en gardant Terminal, Téléchargements et Démarrer/vérifier groupés. Trois tests couvrent le parsing des ports TCP IPv6 en écoute, UDP liés et l’exclusion des connexions TCP établies.

Sous un bail scheduler partagé (4 096 Mio, 2 threads, verrou `cargo-target:native-track-content-desktop`), `cargo test --locked --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2` passe : **193 réussis, 0 échec, 1 ignoré**. `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` et le build GUI diagnostics passent; l’avertissement `open_journal` a disparu, cinq avertissements `dead_code` restants concernent d’autres éléments. Rustfmt ciblé sur les trois modules concernés et sur le bloc modifié de la barre, ainsi que `git diff --check`, passent. Le contrôle rustfmt complet d’`app.rs` signale encore des blocs préexistants hors de cette barre. `netstat.exe -ano` s’est exécuté sur ce poste et a renvoyé 42 lignes TCP `LISTENING` et 130 lignes UDP. Les captures egui après correction, à [980 × 680](../../../work/audit-bottom-panel-2026-10-06-02/tools.png) et [1280 × 820](../../../work/audit-bottom-panel-2026-10-06-03/tools.png), ont été inspectées; le journal/panneau est visible et la barre ne se chevauche plus.

Aucun shell PowerShell n’a été démarré par l’audit, et la fenêtre Desktop/WebView2 n’a pas été ouverte; la séparation de processus et la géométrie du panneau ne sont donc pas validées en fenêtre réelle.
