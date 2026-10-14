# Retours de problème du Navigateur — 14 octobre 2026

## Demande et portée

La capture utilisateur montre le Navigateur intégré de Track Content Desktop. Le texte de statut permanent dans la zone Flow doit disparaître; les messages d’erreur et de blocage doivent apparaître en bas dans une zone que l’utilisateur peut fermer. L’utilisateur a confirmé que cette règle concerne **le Navigateur seulement**.

## Comparaison avant modification

La capture fournie mesure 1936 × 1052. Elle montre sous le titre du projet un blocage d’import (« Les données métier de ce projet ne sont pas importées dans Desktop. »), puis sous les commandes Flow deux lignes persistantes d’aide et de préparation. Le bas de fenêtre marqué en bleu sert d’emplacement à la nouvelle zone de retour.

Le code source correspondant était `Workspace::compact_browser_ui` dans `src/sites.rs` et `FlowBrowser::status_ui`, `project_context_ui` et `project_controls_ui` dans `src/sites/flow_browser/ui.rs`. Les messages d’échec du navigateur, du contexte Flow, de la synchronisation des favoris et de WebView2 provenaient de sources différentes.

## Proposition

Les images ci-dessous sont des compositions de la capture fournie, sans les annotations rouge, verte et bleue. Elles illustrent les deux états attendus :

- [Navigateur sans problème](navigator-no-message-proposal.png) — aucun bandeau n’est réservé; le texte d’aide permanent est retiré.
- [Navigateur avec un problème](navigator-bottom-error-proposal.png) — l’avertissement de données métier apparaît dans un bandeau bas, accompagné de **Fermer**.

Le bandeau s’affiche uniquement lorsqu’un problème est actif. Le fermer masque les messages courants jusqu’à ce qu’ils disparaissent; un nouveau message ou un message modifié reste visible. Le bandeau réserve sa hauteur avant le rendu central afin que la fenêtre enfant native CEF reste au-dessus de cette zone. Cette règle s’applique uniquement à l’écran Navigateur.

Les messages d’erreur de navigation et de WebView, les erreurs Flow et de contexte de projet, les retours de synchronisation ou de migration des favoris, les erreurs génériques et les problèmes détaillés des rapports d’import sont regroupés dans cette zone. Les états neutres de progression et les aides permanentes ne sont plus affichés. Le rapport d’import et la reprise d’un import en attente gardent leurs actions dans leur panneau d’opération; en plein écran, les messages d’échec et d’avertissement de ces rapports apparaissent aussi dans cette zone.

## Limites de la comparaison

L’identité du build de la capture source est inconnue. Les images sont des maquettes composites déterministes, pas des captures du binaire modifié. Une capture de la fenêtre après lancement du nouveau build reste nécessaire pour confirmer le placement réel avec CEF.

## Suivi — en-tête plus compact et blocage en bas — 14 octobre 2026

La nouvelle capture de référence [baseline-user-capture-blue-frame.png](baseline-user-capture-blue-frame.png) a été jointe avec cette demande. Elle mesure 1919 × 1023 et montre l’écran Navigateur, Google ouvert, le contexte FLOW avec **Une minute pour commencer**, les boutons média désactivés et le même avertissement du projet dans l’en-tête et le bandeau bas. Le cadre bleu et les autres tracés des captures sont des annotations de repérage, pas des éléments de l’interface. L’identité du build de cette capture utilisateur reste inconnue.

Au début de l’audit, `agent-control status` a détecté une fenêtre Navigateur au viewport 1280 × 820 points. Son binaire chargé avait le SHA-256 `9e0b377d5e61b6fc5097d1bbdf076758cf7aa65e44e739e5894fe2ab675c339b`. La [capture native avant correction](pre-correction-live-native-1280x820-old-build.png), SHA-256 `7d352fc302c91a23c2e6feb6a1f90f84ad4903dc1334b10b82479ee53b0e5119`, montre l’ancienne carte Flow empilée et l’aide générique. Elle couvre le framebuffer egui, pas le HWND enfant CEF.

### Comparaison préalable du code et de la capture

Le rendu large vient de `Workspace::browser_panel_header_ui` dans `native/track-content-desktop/src/sites.rs` et `FlowBrowser::project_context_ui` / `project_identity_ui` dans `native/track-content-desktop/src/sites/flow_browser/ui.rs`. Le code présente **FLOW**, **PROJET CIBLE**, le titre exact puis `import_block_reason`; il ajoute aussi sous le bandeau l’aide « Ouvre un favori ou saisis une adresse HTTP/HTTPS. Tous les domaines sont accessibles. ». La capture fournie montre ces mêmes libellés et placements, plus **Sélectionner les médias** et **Importer (0)** désactivés, **Favoris**, **Ouvrir** et le message inférieur avec **Fermer**. Le parcours **Navigateur** appelle `navigator_browser_ui`, qui active le regroupement en bas. Avant ce suivi, `error_feedback_messages()` ne transmettait pas au bandeau le blocage métier encore affiché en haut.

La capture utilisateur n’identifie pas son build. Son état avant modification correspond aux contrôles dessinés par l’ancien code; le navigateur CEF y montre Google, ce que le framebuffer natif seul ne peut pas certifier.

### Proposition et contrat visuel

La [maquette révisée](navigator-compact-context-error-proposal.png) compose les changements sur cette capture : **FLOW** devient une pastille compacte, **PROJET CIBLE** et le titre occupent une seule pastille, le blocage métier n’apparaît qu’en bas, et l’aide générique disparaît. Les actions visibles restent identiques et désactivées lorsque les données métier manquent. La zone CEF a été remontée de 27 px pour représenter la hauteur libérée; le message inférieur reste ancré au bas de fenêtre. C’est une composition déterministe, pas une capture post-build.

Le code doit garder les textes et actions, appliquer les couleurs du thème clair/sombre de l’application, masquer les problèmes de projet dans l’en-tête du seul écran Navigateur et les ajouter au bandeau inférieur fermable. Dans le dock compact, le contexte et ses gardes restent affichés comme avant. **Médias du projet** et **Choisir un projet** gardent leurs conditions actuelles.

### Revue de la maquette avant code

L’image a été comparée à la capture et aux sources ci-dessus. Elle conserve le shell, la page Google capturée, l’onglet Google, les boutons du bandeau et leur état désactivé, ainsi que le texte inférieur et **Fermer**. Elle supprime les cadres de repérage, le message d’en-tête et la ligne d’aide; le titre du projet reste complet et les libellés FLOW / PROJET CIBLE restent lisibles. Aucun contrôle ou état métier supplémentaire n’est introduit. L’empreinte de la capture utilisateur ne permet pas de prouver une correspondance exacte de build.

### Audit du code et revue visuelle après implémentation

Le contexte large utilise une rangée compacte avec les couleurs du thème; son titre est tronqué seulement si nécessaire et reste lisible au survol. Le blocage métier (`import_block_reason`) est masqué dans l’en-tête du plein écran et affiché dans le bandeau inférieur. L’audit a aussi déplacé les erreurs détaillées des rapports d’import, les avertissements de reprise et le résumé d’échec qui restait dans le contexte Flow. **Fermer** masque maintenant le bandeau entier, même lorsqu’une relance Chromium est proposée. Le dock compact garde son contexte local. Les gardes et actions **Médias du projet**, **Choisir un projet**, sélection et import restent dans leurs propriétaires et conservent leurs conditions.

**Contrôle de code :** relecture de `browser_panel_header_ui`, `browser_error_messages`, `FlowBrowser::error_feedback_messages`, `inline_project_context_ui`, des rapports d’import et du comportement de fermeture. La capture à 1280 points a révélé que le seuil de 1400 empêchait le bandeau compact d’apparaître dans la fenêtre active; `BROWSER_FLOW_CONTEXT_INLINE_WIDTH` est passé à 1200 points. Les erreurs de blocage métier et les retours des rapports d’import sont regroupés en bas, les doublons exacts sont éliminés et **Fermer** masque le bandeau courant.

**Build et contrôle visuel :** `Build-AgentUpdate.mjs --diagnostics --activate` compile et active le binaire `4f22971f5fb587e1e3cdeb3ed64d3121af2a8e3863c68c2d8fc7f7940c8df803`. `rustfmt --edition 2024 --check` ciblé et `git diff --check` ciblé passent. Le contrôle visuel post-build a été réalisé dans la fenêtre au viewport 1280 × 820; la [capture native](post-build-native-1280x820.png), SHA-256 `259c56e40f072f89a5525e985fd3f6d60e34b9fde1f4eaf9acbd9cad0d2e689d`, montre FLOW et le projet sur une seule ligne, les actions média à droite, l’aide retirée et les blocages dans le bandeau inférieur avec **Fermer**. Elle affiche aussi un retour CEF « restauration des pages invalide ou déjà en cours »; la garde `BeginRestore` qui l’émet dans `browser-runtime/src/host.rs` est hors de cette correction d’interface et reste à diagnostiquer. Le framebuffer egui n’inclut pas le HWND enfant CEF et aucun endpoint CDP `chrome_sites` n’était actif; le rendu de la page et son placement réel restent donc à confirmer. Aucun test n’a été ajouté ou lancé. Le build a émis un avertissement Cargo sur `src/main.rs` partagé entre deux cibles ainsi que trois avertissements Rust `dead_code`.
