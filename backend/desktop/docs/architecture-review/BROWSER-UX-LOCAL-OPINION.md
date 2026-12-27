# Avis local — Refonte de l'écran Navigateur intégré

- **Date :** 2026-12-26. **Base lue :** `main` @ `9a5763b2`, plus `Tabstrip.svelte` modifié et non commité.
- **Méthode :** lecture de code seule, sans build, test ni commit. Je n'ai pas observé le logiciel ouvert : les effets décrits sont déduits du code.
- **Emplacements :** interface sous `resources/ui-v2/src/` ; `host.rs`, `native_*.rs` et `protocol.rs` sous `browser-runtime/src/` ; `media_helpers.rs`, `flow_browser.rs` et `flow_browser/` (`embed.rs`, `controller.rs`) sous `src/sites/` ; `browser_dispatch.rs` sous `src/ui_bridge/handlers/` ; `mod.rs`, `agent_live.rs`, `host_cef_slot.rs` et `cef_compositor.rs` sous `src/ui_v2/`.

## 0. Verdict global franc (Accord / Désaccord avec le Cloud)

**D'accord avec la direction visuelle, pas avec l'ordre des travaux.** Le Cloud veut monter dans la barre de titre trois commandes : deux ne font rien pour l'utilisateur, la troisième ouvre une fenêtre presque vide. Il faut les rebrancher avant de les mettre en avant.

1. **`Importer (N)` est sans effet.** Le clic (`NavigatorWorkspace.svelte:266`) devient `MediaImport` (`browser_dispatch.rs:246`), puis tombe dans `_ => {}` (`media_helpers.rs:2034`), alors que le pont a répondu `ok: true`. `Vérifier`, `Dossier` et `Libérer` (lignes 315-317) finissent au même endroit.
2. **`Capturer des médias` est sans effet pour un humain.** `toggle_media_picker` exige un contrôleur (`flow_browser.rs:1869-1873`), créé seulement si `controlled` est vrai (lignes 2923-2944). Cette valeur est fausse au départ (ligne 498) et seules les commandes d'agent l'activent (`agent_live.rs:641-658`). L'erreur est ignorée par `let _ =` (`media_helpers.rs:2003`). L'ancienne interface appelait `switch_mode(true)` ; ce code a disparu avec `flow_browser/ui.rs` au commit `6280e730`, mais `docs/sites-integration.md:243` décrit toujours ce parcours.
3. **`Médias N` ouvre une coquille.** La fenêtre n'affiche que des identifiants de projet et d'opération (`NavigatorWorkspace.svelte:434-451`) et masque toute la page web pendant ce temps (`browser.svelte.ts:85-87`).

| Point Cloud | Avis | Ce que je change |
| :--- | :--- | :--- |
| 1. Barre vers le titre | Accord sur l'objectif | Rebrancher d'abord, puis régler largeur et infobulles (section 1) |
| 2. Sessions sur une ligne | Accord | Les 180–200 px sont un plafond (liste bornée à 156 px, `navigator-workspace.css:483`), pas une constante |
| 3. Favicons | Accord, option A | Un favicon distingue deux sites, pas deux onglets Google : garder le titre au survol en mode compact |
| 4. Haut du rail | Accord | `+` et `Ctrl+T` n'ouvrent pas la même page (section 4) |
| 5. Mode 48 px | Déjà livré pour l'essentiel | Initiales, `+`, sessions et état actif existent (`NavigatorRail.svelte:213-257`) ; restent l'ordre, les favicons et la fermeture d'un onglet |
| Contrainte Win32 | Bonne conclusion, motif inexact | Le masquage total est un choix de câblage (section 2) |

## 1. Analyse de la fusion navigator-toolbar -> Titlebar (dont responsive & mode dock)

**Partage d'état.** `browser.svelte.ts` est déjà un magasin global, chargé sans cycle par `state.svelte.ts:387`. Je créerais `lib/navigatorActions.svelte.ts` avec les valeurs dérivées de `NavigatorWorkspace.svelte` (lignes 36-59 et 212-221), puis **un seul** composant `NavigatorActions.svelte` à deux variantes, titre et dock. Le `TitlebarBrowserActions.svelte` du Cloud obligerait à dupliquer les boutons pour le dock. `Titlebar.svelte` ne gagne qu'un montage différé (`AsyncView`) avant `tb-actions-group` (ligne 490).

**Largeur.** Le Cloud cite `Titlebar.svelte` et `shell.css`, mais pas `shell-overhaul.css:287-291`. À partir de 1181 px, la zone centrale réserve 356 px pour les piliers du Studio, même quand elle ne contient que le bouton `Studio`. En dessous, elle n'a plus de minimum et ignore la largeur de son contenu (`shell.css:47`) : ce bouton peut être recouvert.

Place disponible pour les nouvelles actions, calculée depuis le CSS avec des libellés mesurés hors application et un nom de projet à sa largeur maximale :

| Fenêtre | CSS actuel | Centre ramené à 96 px |
| :--- | ---: | ---: |
| 1360 px (taille d'ouverture, `mod.rs:132`) | ≈ 298 px | ≈ 558 px |
| 1181 px | ≈ 280 px | ≈ 540 px |
| 1080 px | non garantie | ≈ 450 px |
| 980 px (minimum, `mod.rs:133`) | non garantie | ≈ 404 px |

Il faut environ 212 px en navigation, 317 px avec `Détacher (2FA)` et 414 px en capture. L'état capture déborde donc **dès la taille d'ouverture** et rogne le nom du projet, seule zone qui peut rétrécir. Je fixerais le centre à 96 px sur cet écran et, sous 1020 px, réduirais la pilule à `● 12` ; `Importer (N)` et `×` restent visibles.

**Infobulles : angle mort du Cloud.** Dans la barre de titre, `tooltip.ts:98-107` place toujours l'infobulle sous le bouton, vers y = 40 px. La barre actuelle de 38 px sert de tampon. Sans elle, l'infobulle tombe dans la zone découpée pour CEF et n'est plus dessinée. Les nouvelles actions doivent garder un libellé visible ; pour les icônes existantes, essayer l'attribut `title` natif.

**Dock : je confirme, il garde sa barre.** `.dock-scrim` et `.dock-rail` partent de 38 px (`navigator-workspace.css:870-893`), et `Sessions et onglets` y est le seul accès aux sessions (`NavigatorWorkspace.svelte:247-253`).

**Gain réel :** 38 px ici ; les 32 px du bandeau d'onglets viennent de `Tabstrip.svelte:7`.

## 2. Contrainte Win32 / CEF (rail ancré vs survol, transition width, tiroir interne)

**Rail ancré et tiroir interne : je confirme pour les premiers lots.** Le motif est en revanche inexact : Windows sait découper un trou partiel, c'est notre câblage qui masque tout.

- `resolve_sites_slot_mode` (`mod.rs:65-79`) ne connaît que « visible » ou « masqué ».
- `Bounds.occlusion` et `apply_occlusion` (`native_viewport.rs:418-467`) découpent déjà un rectangle, mais l'hôte leur envoie toujours `None` (`media_helpers.rs:2244`). L'ancien menu « + » s'en servait, avec un scénario de contrôle sur pixels réels (`docs/agent-first/live-control.md:21`).
- `externalOverlayActive` masque la page dès que `app.popover` existe, où qu'il soit (`NavigatorWorkspace.svelte:69-82`). La mémoire du projet réserve pourtant le masquage aux popups qui couvrent vraiment la page (`memory/agents/07-logiciel-de-bureau.md:254`).

**Une superposition sans clignotement paraît donc faisable**, sans changer le protocole CEF. Il faudrait transmettre les rectangles dans `BrowserViewportRequest` (`src/ui_bridge/browser.rs:15-20`), les retirer de la région du slot (`host_cef_slot.rs:365-403`) et les garder dans celle de WebView2 (`cef_compositor.rs:591-621`). La page ne changerait pas de taille. Limites : bords droits, ni ombre ni glissement animé, décalage possible d'une ou deux images. Un prototype doit le prouver avant toute promesse de rail au survol.

**`transition: width 160ms` : à supprimer** (`navigator-workspace.css:27`). Chaque image de l'animation déclenche `ResizeObserver` (`NavigatorWorkspace.svelte:162`), un appel RPC sans déduplication (`browser.svelte.ts:89-103`), un réveil de l'hôte (`browser_dispatch.rs:288`), deux découpes de fenêtre, un `Command::Bounds` (`embed.rs:1231-1249`) et un recalcul de la page. Cela fait environ 10 passages par bascule à 60 Hz (calculé). Entre deux, la bande découverte n'est pas peinte (`host_cef_slot.rs:122`). Je passerais la largeur en instantané et limiterais `syncViewport` à un envoi par image, seulement si le rectangle a changé.

## 3. Favicons (CEF natif vs UI v2 vs hybride)

**Rien n'existe aujourd'hui :** aucun événement (`protocol.rs:526-624`), aucun rappel dans `Display` (`host.rs:2795-2856`), aucun champ dans le snapshot (`media_helpers.rs:1729-1741`). En revanche, la crate `cef` 154.5.0 déjà épinglée expose `on_favicon_urlchange`, `download_image` et `Image::as_png`.

**Je recommande A, avec l'initiale actuelle en repli.** L'option B demande un catalogue à entretenir et n'aide pas hors des sites connus. Un résolveur côté interface ferait contacter les sites par WebView2, hors du profil de la session. Avec `is_favicon = 1`, CEF n'envoie ni n'accepte de cookies.

**Transport.** Une image bornée à 32 × 32 px pèse au plus environ 5,7 Ko en base64 (calculé), sous la limite de 16 Kio au-delà de laquelle `emit` abandonne l'événement sans rien signaler (`host.rs:592-606`). Elle ne doit pas entrer dans le snapshot, relu toutes les 500 ms (`NavigatorWorkspace.svelte:168-176`) : il porterait une clé `faviconKey`, et l'interface lirait chaque image une seule fois par `browser.favicon.get`. À la réception, vérifier que l'onglet n'a pas changé de site.

**Coût réel : une quinzaine de fichiers.**
- Runtime : `protocol.rs` (10 vers 11, test ligne 274), `host.rs`, `lib.rs`, nouveau `favicons.rs`, puis reconstruction, sessions CEF fermées.
- Hôte : `embed.rs`, `flow_browser.rs`, `media_helpers.rs`, `browser_dispatch.rs`, `src/ui_bridge/browser.rs`.
- Interface : `types.ts`, `browser.svelte.ts`, `NavigatorRail.svelte`.
- Contrôles de version : `packaging/Build-AgentUpdate.mjs:34`, `agent-control/core.mjs:100`, données de test `embed.rs:1734` et `src/editing_studio/native_export/engine_tests.rs:27`.
- Tests : taille bornée, image invalide, icône périmée après navigation, ancien protocole refusé.

## 4. Raccourcis clavier avec focus CEF

| Raccourci | Focus dans la page CEF | Focus dans l'interface |
| :--- | :--- | :--- |
| `Ctrl+T` | Intercepté : `on_chrome_command` ouvre une page vide, focus dans l'adresse (`native_commands.rs:45`, `host.rs:1091-1126`) | Rien (`App.svelte:278-369`) |
| `Ctrl+W` | Non intercepté : Chrome ferme la page, puis `on_before_close` rétablit la sélection (`host.rs:3186-3356`) | Rien |
| `Ctrl+Tab`, `Ctrl+1` à `9` | Interceptés, mais sur l'ordre global : ils peuvent ouvrir un onglet que le filtre de session cache (`host.rs:1128-1140`) | Rien |
| Bascule du rail | Aucun chemin : pas de gestionnaire clavier (`host.rs:2268-2284`) | À créer |

`Ctrl+T` n'est donc **ni perdu, ni à relayer**. Trois réserves avant de l'afficher :

1. **Pas de preuve en conditions réelles.** Le smoke documenté ne valide pas les raccourcis clavier (`docs/sites-integration.md:226`).
2. **Il contourne le verrou de capture.** Le bouton `+` refuse d'ouvrir une page pendant une capture (`flow_browser.rs:1723-1726`), mais le runtime ignore ce verrou. Or changer d'onglet actif supprime le contrôleur (`flow_browser.rs:2860-2864`) : la sélection en cours serait perdue. `Ctrl+W` présente le même risque.
3. **Deux résultats différents.** `+` ouvre Google sans focus dans l'adresse (`host.rs:1853-1860`), `Ctrl+T` une page vide prête à la saisie. Je retiendrais le second pour les deux.

**Réponse :** `Ctrl+T` peut s'afficher après un essai réel et l'ajout des touches dans `App.svelte` pour le focus interface. Pour `Ctrl+W`, intercepter `IDC_CLOSE_TAB` et réutiliser `ClosePage` (`host.rs:1886-1930`), qui affiche l'onglet voisin avant de fermer. Pour le rail, aucun raccourci au départ : `Ctrl+Maj+B`, `Ctrl+J` et `Ctrl+K` sont déjà pris (`App.svelte:297-328`).

## 5. Proposition d'ergonomie consolidée & angles morts corrigés

**Barre de titre (40 px) :** à droite, avant les icônes actuelles, `Médias N`, `Détacher (2FA)` si utile et `Capturer des médias`. En capture : `Médias N`, `● N sélectionnés`, `Importer (N)` et `×`.

**Rail de 224 px, de haut en bas :**
1. quatre raccourcis en icônes de 28–30 px (SVG déjà présents), bouton replier à droite ;
2. onglets de 32 px, avec `×` visible au survol et au focus clavier ;
3. `+ Nouvel onglet` juste après le dernier onglet ;
4. pied d'une ligne : `● Principal · Tous (3) ▴` et Favoris.

`railTab` (`browser.svelte.ts:14`) reçoit la valeur `sessions`. Choisir une session ou presser Échap ramène aux onglets.

**Rail de 48 px :** déplier en haut, onglets, `+`, puis une seule pastille de session. Ajouter le clic milieu : rien n'y permet de fermer un onglet aujourd'hui.

**Autres angles morts à corriger :**
- **Onglets qui semblent perdus :** quand une session filtre la liste, afficher `Recherche · 2 sur 7`.
- **Notifications invisibles :** elles s'affichent en bas à droite (`shell.css:1688-1691`), donc dans la zone CEF. Ici, les placer sur le rail.
- **Menu contextuel coupé :** il manque à la liste de `externalOverlayActive`.
- **Survol qui efface la page :** passer sur l'icône de barre latérale ouvre son aperçu (`state.svelte.ts:575-580`) et masque tout le web. Ici, n'ouvrir qu'au clic.
- **Préférence oubliée :** l'état replié n'existe qu'en mémoire (`media_helpers.rs:1044` et `1133`). L'enregistrer.
- **Erreur de catalogue cachée :** `Réessayer le catalogue` (`NavigatorRail.svelte:558-564`) passerait dans le tiroir. Ajouter une alerte sur le pied du rail.

## 6. Plan d'implémentation recommandé (lots, fichiers, tailles, risques)

| Lot | Objectif | Risque |
| :--- | :--- | :--- |
| 0 | Captures actuelles, maquette, validation de l'utilisateur | Faible |
| 1 | Rebrancher Capturer, Importer et Médias | Moyen |
| 2 | Rail et barre de titre, interface seule | Moyen |
| 3 | Favicons et raccourcis CEF, un seul changement de protocole | Élevé |
| 4 | Superposition partielle, si le prototype est propre | Élevé |

**Lot 0.** Le skill `native-ui-ux-motion` exige une maquette avant le code. Or aucune maquette du Navigateur ne reste sur disque : le commit `b9aade07` les a supprimées, et `docs/interface-ui-ux-reference.md:2015` pointe encore vers la V3. Capturer les pixels réels de la fenêtre à 1360 × 860 et 980 × 680, en clair et en sombre : navigation, connexion, capture, bandeau, erreur, tiroir Sessions, mode 48 px. Dans `design/native-desktop-mockups/`, Git ignore les PNG (`.gitignore:210`) : le README doit porter toute la spécification.

**Lot 1.** Créer `src/sites/flow_browser/capture_actions.rs` à partir de `flow_browser/ui.rs`, tel qu'avant `6280e730`. Remplacer `_ => {}` par des branches explicites, pour que le compilateur signale tout oubli. Restaurer dans `controller.rs:79-88` la revérification retirée, afficher les erreurs et envoyer `Médias` vers Visuels (`NavigatorWorkspace.svelte:228`). À annoncer dans l'interface : la première capture **ferme CEF puis rouvre les onglets** (`flow_browser.rs:2134-2139`).

**Lot 2.** Aucun fichier Rust, sauf pour enregistrer l'état du rail.
- Créer `navigatorActions.svelte.ts` (≈ 3 Ko), `NavigatorActions.svelte` (≈ 5 Ko) et `NavigatorSessionsDrawer.svelte` (≈ 8 Ko, extrait de `NavigatorRail.svelte:429-565`).
- Modifier `NavigatorRail.svelte`, `NavigatorWorkspace.svelte`, `Titlebar.svelte` et `navigator-workspace.css` (tous sous 26 Ko), `browser.svelte.ts`, `state.svelte.ts` et `App.svelte`.
- Écrire les règles de titre dans `shell-overhaul.css` (7 011 o) : `shell.css` (38 551 o) approche du plafond.

**Lot 3.** Regrouper favicons, `IDC_CLOSE_TAB` et verrou de capture dans le protocole 11. `host.rs` pèse 151 385 o : garder le nouveau code dans `favicons.rs`. Un écart de version entre runtime et hôte bloque l'ouverture du navigateur.

**Lot 4.** `src/ui_bridge/browser.rs`, `browser_dispatch.rs`, `mod.rs`, `host_cef_slot.rs`, `cef_compositor.rs`, puis l'envoi des rectangles côté interface. Il corrigerait aussi menus, infobulles et notifications. Le rail au survol se décide ensuite.

**À la fin de chaque lot :** audit de code, revue visuelle aux tailles et états de la maquette, `pnpm check` et `pnpm build` pour `dist/`, porte de maintenance à pleine puissance. Avant le lot 2, commiter l'existant : `Tabstrip.svelte` et `dist/` sont déjà modifiés.

**Décision attendue de l'utilisateur :** je recommande l'ordre 0, 1, 2, 3. Pour voir la nouvelle interface plus tôt, le lot 2 peut passer avant le lot 1, à condition de masquer d'ici là les commandes qui ne font rien.
