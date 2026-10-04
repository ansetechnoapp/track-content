# Plan documentaire Desktop à deux interfaces — 3 octobre 2026

## Contexte

L’utilisateur veut conserver l’interface Rust existante, utiliser `/tools` dans la fenêtre du logiciel, continuer le développement quotidien dans le dossier courant et éviter les worktrees/copies de sources. Il demande un plan documentaire détaillé et confie les décisions du plan à l’agent.

Ce lot porte sur la documentation et les règles applicables. Il ne livre pas l’intégration et ne lance aucun serveur, compilation, import ou écriture CapCut.

## Faits observés

- Rust/eframe/egui et Wry/WebView2 sont déjà dans le dépôt; `sites.rs` construit une vue enfant de la fenêtre native, avec profil, bornes et politique fournisseur.
- La politique Sites est limitée au HTTPS/fournisseur et aux téléchargements image/vidéo. Elle ne couvre pas `/tools` HTTP local ni ses exports documentaires.
- `/tools` dépend de Vinext/API. `dev-local.mjs` utilise 3100 pour l’app par défaut et 8788/8789/8790 pour ses services; il peut arrêter une instance app correspondant à son lock.
- `/api/tools/health` existe et agrège vidéo/Speech; il ne prouve pas l’identité du dépôt, le propriétaire ou la disponibilité durable D1.
- La navigation web utilise URL puis `sessionStorage`; `toolsSearch` accepte `projectId`, `tool`, `capcutDraftId`, `capcutMediaId`.
- D1/IndexedDB et SQLite Desktop ont des autorités distinctes. L’import navigateur vers Desktop ne remplit pas un profil WebView et ne constitue pas une synchronisation continue.
- Les résolveurs worker/script bridge cherchent `runtime/node.exe` à la racine détectée; le runtime préparé du dépôt est sous `native/track-content-desktop/runtime`. Le mode Release quotidien doit qualifier ce layout.
- Le packager historique copie des sources dans un staging et ne livre que `app/domain` côté application web; le paquet existant ne fournit pas `/tools` complet.
- Les audits du 3 octobre conservent une parité native complète de 0/18 modules démontrés. Ce chiffre n’affirme pas l’absence de fonctions utilisables.

## Cause confirmée / raisonnement

Le périmètre antérieur associait portage natif global, données, parcours métier et distribution autonome. La présence des adaptateurs et d’une WebView ne suffisait pas à assurer un flux utilisateur complet. Réutiliser la surface web demande un contrat de session/services/exports et d’identité, sans changer le framework de fenêtre.

Les annonces d’un résultat rapide ou d’une sélection native synchronisée par simple URL n’avaient pas de preuve. Le plan les remplace par des portes de validation et des mesures par étape, sans estimation calendaire.

## Décisions et résolution documentaire

- [Plan détaillé](../../native/track-content-desktop/docs/desktop-hybrid-plan.md), version 1.0 : 12 décisions D01–D12, architecture, autorités, profils, cycle des services, runtimes, exports, concurrence, huit lots L0–L7 et quinze scénarios H01–H15.
- Conserver Rust/egui/Wry; deux destinations native et Tools, une seule WebView active, profil Sites séparé. Aucun changement Tauri dans ce lot.
- Priorité à un mode développement local depuis le dépôt unique; aucun ZIP ni staging de sources comme cycle quotidien. Distribution différée, paquets historiques conservés.
- Premier parcours : documents/prompts/mémoire copiables et téléchargeables, puis Reuse avec précontrôle, rapport, conservation et idempotence. Qualification utilisateur encore à exécuter.
- [AGENTS.md](../../AGENTS.md) §2/§11 aligné : exception Tools manuelle locale, politiques fermées, pas de nouvelle permission d’automatiser l’UI, autorités persistantes et dossier unique.
- README Desktop, index/guide agent-first, référence UI/UX, guide Sites, matrice de parité et guide packaging pointent vers la cible avec mention « non implémentée ».

## Incidents de préparation et corrections

- Deux lectures ont utilisé des noms de chemins supposés (`studio-navigation.ts`, `app/lib/db.ts`) absents. Cause : extrapolation du nom de fichier avant vérification de l’inventaire. Les contrats ont été retrouvés dans `studio-session.ts` et `production-database.ts`, lus directement; aucune écriture ne dépendait des chemins erronés.
- Une mise à jour multi-fichiers par `apply_patch` a été refusée : le contexte proposé pour le guide packaging était une fraction d’un long paragraphe, pas une ligne complète. Le diff a confirmé qu’aucun des changements de ce patch n’avait été appliqué. Le titre exact du fichier a été relu et le patch corrigé est passé.
- Une commande de lecture a retourné code 1 sans sortie exploitable. Sa cause n’a pas été confirmée; les lectures et vérifications ont été relancées avec `login: false`, avec résultats lisibles. Aucun succès n’a été déduit du retour vide.

## Prévention

- Utiliser `rg --files` et les imports observés avant de construire des chemins de lecture. Pour un patch, reprendre des lignes complètes présentes; contrôler le diff après un refus.
- Ne pas répéter des endpoints de santé existants sous un autre nom, ni confondre HTTP 200, identité et persistance durable.
- Ne pas assimiler une fonction web intégrée à une parité native terminée. Les validations historiques gardent leur snapshot et leur date.
- Ne pas créer de worktree, clone, miroir ou snapshot de sources pour appliquer les futurs lots. Logs/fixtures restent des données dans le dépôt.

## Validation documentaire

- `git diff --check` réussi après les mises à jour documentaires; les avertissements Git LF→CRLF décrivent la normalisation du poste, pas une erreur de contenu.
- Contrôle Node final en lecture seule : 37 liens locaux résolus, onze fichiers documentaires concernés, douze décisions uniques, huit lots uniques, quinze scénarios uniques, clôture des blocs de code cohérente, aucun échec. Ce contrôle inclut les liens de cette mémoire et de l’index.
- Aucune suite applicative, aucun build ni scénario H01–H15 exécuté dans ce lot documentaire.

## Limites

Le lancement depuis le dépôt, le résolveur Release, l’écran Tools, le pont d’état fixe et les contrats d’identité restent à implémenter/valider. L’existence des documents ne modifie pas le catalogue CLI ni ses capacités. Aucun service ou projet utilisateur n’a été modifié et aucun paquet ancien n’a été supprimé.
