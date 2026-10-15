# Sessions navigateur isolées — proposition pré-code

Date : 14 octobre 2026. Surface ciblée : rail de pages du navigateur CEF dans **Sites et médias** / panneau **Navigateur**. Ce document spécifie une proposition; il ne décrit pas une fonction actuellement présente.

## Sources et état de preuve

- Le code courant a été compilé via `native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics` sous le bail Cargo partagé. Binaire de capture : SHA-256 `ccdf0d5516ae7f5b3320c991aac6fd15606311210c303d7ca1a5e7223585d829`; build du 14 octobre 2026, 16:52 UTC. Runtime embarqué : CEF 154.0.34 / Chromium 154.0.8037.98, x64.
- Capture native initiale de la build, fenêtre complète et pixels du HWND CEF, profil temporaire isolé : [`initial.png`](../../../work/gui-diagnostics/multi-account-browser-baseline-2026-10-14/initial.png), 1600 × 980, SHA-256 `c6f2728459d26410df67d49fa10935e9ade6865e7840381037699aed5d4ca667`. Le site affiché est une fixture loopback synthétique; elle n’utilise aucun compte.
- Le scénario complet de redimensionnement a ensuite échoué sur la capture du pixel CEF après réduction (erreur « Le contenu Chromium est absent après le rétrécissement »). [`report.json`](../../../work/gui-diagnostics/multi-account-browser-baseline-2026-10-14/report.json) conserve le diagnostic; les pixels après réduction ne sont pas qualifiés. La capture initiale reste une baseline valable pour l’état large.
- L’image large est un montage déterministe sur cette baseline. L’image compacte est une proposition dessinée, car aucune capture actuelle correspondante du rail compact avec HWND CEF n’a été obtenue.

## Texte exact et hiérarchie proposée

### Rail large

1. En tête du rail, le libellé **SESSION ACTIVE**, puis un bouton-sélecteur **Personnel** avec chevron et un bouton **…**. Noms et comptes montrés dans les mockups — **Personnel**, **Travail**, ainsi que **Exemple Service** — sont des exemples synthétiques.
2. Le menu du sélecteur liste le nom, le nombre de pages et l’état actif de chaque session. Il expose **Nouvelle session** et **Renommer « Personnel »…**.
3. Sous le sélecteur, le rail conserve le libellé existant **ONGLETS**, **+** (nouvel onglet) et le compte d’onglets. Les pages restent toutes visibles, y compris celles d’autres sessions. Chaque entrée garde le titre/la destination et porte un badge de session; l’étiquette secondaire montre le nom de session. L’état fermé du sélecteur est montré dans `proposed-wide-session-closed.png` afin que ces badges restent visibles.
4. Le menu d’une page ajoute **Ouvrir cette page dans une autre session…**. Le sous-menu sélectionne une session cible. L’action crée une page distincte à la même URL dans le contexte cible; elle ne déplace ni ne modifie la page source.
5. Si les 32 pages sont déjà ouvertes, la création ou la duplication est refusée avec un message lisible. Aucune page ou session n’est remplacée silencieusement.

### Rail compact

- Conserver la densité compacte actuelle. Le bouton de session montre un badge court distinctif (ex. **PE**) avec la couleur constante de la session et un nom accessible/infobulle **Session active · Personnel**. Cliquer ouvre le même choix avec les noms complets. Le dessin compact est un agrandissement explicatif du rail, pas une capture de pixels qualifiée de la build.
- Les pages restent des icônes; leur badge de couleur/initiale identifie le conteneur et l’infobulle donne le nom et l’adresse. Les captures de rendu compact restent à confirmer dans la build réelle.
- Comme le HWND enfant CEF peut recouvrir les fenêtres egui au-dessus du viewport, le menu compact qui a besoin de largeur masque temporairement la vue CEF avec le mécanisme de visibilité déjà existant. Le menu reste devant; une sélection ou fermeture restitue le même HWND et la même page. Ne pas dessiner un popup egui par-dessus une vue CEF visible. Les libellés du menu restent centrés sur les comptes et la navigation; Escape/clic extérieur ferment le menu, sans afficher d’explication moteur.

## Comportements et états

- Chaque page appartient à un seul identifiant de session persistant. Cliquer une page sélectionne aussi sa session comme session active.
- Le sélecteur ouvre la dernière page utilisée de la session choisie; si elle n’a aucune page, il ouvre l’accueil du navigateur dans cette session. **+** crée une page dans la session active.
- Créer une session demande un nom court non vide, normalisé pour les espaces et distinct des autres noms sans ambiguïté. Renommer ne change ni son identifiant stable ni le dossier de données. Les identifiants générés (UUID) sont utilisés pour les chemins, jamais le nom brut.
- Le catalogue vit dans un module dédié `src/sites/browser_sessions.rs`, responsable du schéma, de la validation, des identifiants et de la persistance atomique. Création et renommage passent par des opérations asynchrones; l’UI ne confirme pas l’action avant l’écriture durable, et une erreur reste visible/réessayable.
- Le profil existant `cef-browser/profile/Default` devient la session `default` et reste le profil CEF global historique. Ses cookies, localStorage, favoris Chromium et préférences ne sont ni copiés ni effacés. Le libellé par défaut **Personnel** est une valeur d’interface modifiable, pas le nom du dossier.
- Toute nouvelle session utilise un `CefRequestContext` persistant avec un cache-path enfant distinct de `root_cache_path`; cookies, cookies de session et DOM storage sont laissés à Chromium. Le logiciel ne lit, n’exporte, ne synchronise et ne gère aucun mot de passe.
- Un onglet créé par un lien `target=_blank` ou une popup JavaScript hérite du contexte CEF réel de sa page parente. Le runtime attribue les pages d’après `BrowserHost.request_context()` après création et les relie avec `RequestContext.is_same` / `is_sharing_with`; le nom ou l’ordre d’ouverture ne sont pas des preuves d’appartenance.
- La migration du snapshot d’onglets actuel (URL + sélection, schéma 1) associe chaque page historique à `default`. Le nouveau snapshot sérialise pour chaque page `url + session_id` et l’index actif. Le changement de mode CEF manuel/contrôlé conserve cette association. Un `session_id` inconnu/refusé est une erreur visible et ne retombe jamais silencieusement sur `default`; une sauvegarde invalide ou d’une version future reste conservée.
- La fonction existante de migration des favoris lit le fichier `Default/Bookmarks`; elle ne doit afficher/importer les favoris de la session `default` que lorsque la page cible a `session_id=default`. Les autres sessions gardent les favoris Chromium de leur propre profil. Aucune refonte du gestionnaire ni migration des entrées par compte.
- CDP conserve le refus sûr de sélection ambiguë; avec plusieurs pages, les appels demandent `target_id`. Les actions Flow liées à une page utilisent `page_id + session_id` pour invalider les résultats tardifs et ne réutilisent pas un résultat d’une autre page à URL identique.

## Propriétaires de modules à implémenter après checkpoint

| Module | Changement prévu | Contrat à préserver |
|---|---|---|
| `browser-runtime/src/protocol.rs` | Versionner les commandes/configuration/événements avec `session_id`; refuser une vieille négociation runtime sans ce champ. | Config/Hello et limites de message strictes. |
| `browser-runtime/src/host.rs` | Garder le contexte par session; créer les `RequestContext` persistants; transmettre le contexte au navigateur; hériter le contexte réel des popups; enregistrer l’identité page↔contexte après création. | HWND parent, CEF Chrome style, focus, navigation, ouverture `target=_blank`, limite 32. |
| `src/sites/flow_browser/embed.rs` | Étendre `PageInfo` et le client IPC à l’identité de session. | Page IDs CEF et flux d’événements. |
| `src/sites/browser_tabs.rs` | Snapshot versionné `url/session_id`, migration v1 → `default`, validation d’identifiants et sélection. | Sauvegarde atomique et URL autorisées existantes. |
| `src/sites/flow_browser.rs` | Orchestrer sélection, restauration page→session et changement de mode via le catalogue dédié. | Reprise d’erreurs, génération de session, Flow et limites. |
| `src/sites/browser_sessions.rs` (nouveau) | Catalogue versionné, règles de nommage, ID immuables, sérialisation et sauvegarde atomique asynchrone; migration/refus des données de catalogue. | Ne jamais dériver un chemin du nom visible; conserver snapshots futurs/invalides. |
| `src/sites/browser_tab_rail.rs`, `src/sites.rs` | Sélecteur large/compact, badges par page, menu « Ouvrir dans… », verrouillage pendant restauration/import. | Navigation par rail et géométrie établie. |
| `src/sites/flow_browser/controller.rs` | Attacher Flow à l’ID de page et la session; annuler/revalider événements tardifs même si l’URL est identique. | Ambiguïté CDP refusée, projet et import inchangés. |
| `src/sites/bookmarks.rs` | Afficher l’état du fichier `Default/Bookmarks` comme favoris de la session `default`; bloquer ou différer l’import si le page_id actif cible une autre session. | Lecture périmée et cache valide conservés; ne pas muter Chromium automatiquement. |
| `src/browser_cdp.rs` | Rendre explicite l’association des targets au contexte/page. | Résolution `target_id` obligatoire quand plusieurs cibles sont possibles. |

## Validation réelle à faire avant de déclarer la fonction complète

Utiliser uniquement une fixture HTTP loopback, un `TRACK_CONTENT_DESKTOP_DATA_DIR` temporaire sous `work/`, des identifiants synthétiques et aucun service de compte réel.

1. Créer `Personnel` et `Travail`, vérifier les identifiants stables et chemins enfants distincts, puis ouvrir la même origine et la même URL dans deux pages/contextes distincts. La fixture loopback expose `Set-Cookie` HttpOnly et un endpoint `whoami` qui retourne la valeur reçue.
2. Dans chaque page ciblée par `target_id`, écrire des marqueurs distincts de cookie HttpOnly, `localStorage` et IndexedDB. Lire le cookie avec `whoami` (et non `document.cookie`), relire les deux stockages navigateur dans la session correspondante; vérifier qu’aucune valeur ne traverse vers l’autre contexte. Vérifier aussi que deux pages du même contexte partagent leurs marqueurs. Confirmer que popup et `target=_blank` créés depuis chaque session héritent le contexte qui a réellement initié l’ouverture.
3. Créer plusieurs onglets par session, basculer le sélecteur, cliquer des pages dont l’URL est identique, fermer/réouvrir et renommer. Vérifier que les événements Flow tardifs ou sélecteurs CDP ne choisissent pas le mauvais compte.
4. Fermer normalement le navigateur, relancer l’application avec le même profil de test et les mêmes `session_id`, restaurer pages/selection puis relire les cookies et `localStorage` par `target_id`. Vérifier que les sessions restent isolées et persistantes.
5. Basculer CEF mode manuel ↔ contrôlé et vérifier la reprise des mêmes sessions. Le mode manuel ne doit pas publier d’endpoint CDP.
6. Tester une fixture de snapshot schéma 1 pour démontrer que toutes les anciennes pages deviennent `default`; tester les snapshots invalides/futur et un `session_id` inconnu pour confirmer qu’ils sont préservés et refusés sans fallback. Contrôler que `Default/Bookmarks` reste conservé. Dans une page d’un contexte nouveau, vérifier que le gestionnaire ne présente pas les favoris `default` comme les siens.
7. Ouvrir 32 pages puis déclencher création et duplication pour vérifier le refus explicite. Tester noms vides, trop longs, espaces normalisés et doublons.
8. Capturer le rail large et compact depuis la nouvelle build; comparer aux mockups; ouvrir/fermer chaque menu et contrôler focus/clics, masquage/restauration du HWND CEF et pixels après glisser continu. Vérifier séparation des chemins/profils et absence de lecture de mots de passe.

Le contrôle actuel `--gui-dock-resize-check` a échoué une fois à capturer le pixel après réduction (voir rapport) bien que sa capture initiale affiche correctement Chromium. Le test de redimensionnement doit être ré-exécuté et son défaut corrigé/qualifié avant de s’appuyer sur ses pixels stress. Une capture framebuffer egui seule ne prouve pas le rendu ou la frappe dans l’enfant CEF.
