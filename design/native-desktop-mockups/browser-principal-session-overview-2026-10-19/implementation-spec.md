# Sessions du navigateur — vue « Principal »

Date : 19 octobre 2026. Surface visée : sélecteur de session et liste d’onglets de l’écran natif **Navigateur intégré**; le même rail peut aussi apparaître dans le dock.

## Décision produit

- Chaque session ordinaire reste isolée dans la liste : **Personnel**, **Recherche B-roll**, **test**, etc. La sélection ordinaire n’affiche que les onglets de cette session.
- **Principal** est une vue virtuelle du sélecteur. Elle ne crée pas de profil Chromium, d’identifiant de session, de dossier de données ou de persistance propre.
- Dans **Principal**, toutes les sessions du catalogue deviennent des dossiers dérivés de leur nom. Chaque dossier est déplié par défaut et regroupe les onglets dont `session_id` correspond à cette session. Le compteur **ONGLETS** indique le total visible.
- Cliquer un onglet dans **Principal** l’active dans CEF et laisse **Principal** ouvert. Choisir une session ordinaire revient au filtrage habituel.
- Le bouton **+** en vue **Principal** crée l’onglet dans la session de l’onglet actif. Son infobulle indique ce contexte.
- En largeur compacte, les dossiers restent repliables et visibles avec l’initiale et le nombre d’onglets; le survol donne le nom complet.
- Ouvrir le sélecteur de session, changer de session/vue ou activer/fermer un onglet ferme le menu contextuel d’onglet, afin qu’il ne reste pas attaché à une page masquée.
- Le menu conserve **Nouvelle session**, **Renommer**, la fermeture par Échap/clic extérieur, les états verrouillés et les règles d’accès existantes.
- Le choix d’affichage **Principal** reste en mémoire dans l’interface et n’est pas restauré au redémarrage; la persistance des sessions et des onglets ne change pas.

## Visuels

- [`proposed-session-choice.png`](proposed-session-choice.png) : le menu de session actuel, avec **Principal** ajouté avant les vraies sessions. **Recherche B-roll** reste sélectionnée et seuls ses onglets restent dans la liste.
- [`proposed-principal-overview.png`](proposed-principal-overview.png) : vue **Principal**, avec les dossiers **Personnel**, **Recherche B-roll** et **test** dépliés.
- [`baseline-user.png`](baseline-user.png) : capture jointe par l’utilisateur, 1920 × 1024. L’identité exacte du build n’y figure pas. Les libellés **Google**, **Favoris**, les nombres de pages et les groupes de la maquette sont des données d’exemple synthétiques; le nom des trois sessions vient du texte/capture utilisateur.
- [`render_mockups.py`](render_mockups.py) reconstruit les deux visuels de façon déterministe. La bande supérieure les marque comme maquettes et signale les données synthétiques.

## Comparaison avant code

Le code courant dans `src/sites/browser_tab_rail.rs` filtre les pages par `active_session_id`, affiche le menu de sessions, puis le compteur et les onglets. La capture fournie montre **Recherche B-roll** sélectionnée et le menu des sessions ouvert; la liste visible est limitée à ses dix onglets. Les labels et contrôles visibles correspondent à `navigator_identity_header`, `session_controls` et au rendu de `page_row`.

La proposition ajoute une seule entrée virtuelle et le regroupement par `BrowserSession`. Elle conserve les contrôles visibles et la relation réelle page–session. L’ancien concept de la maquette `browser-multi-account-sessions-2026-10-14` qui montrait tous les profils en une liste plate ne s’applique pas à cette décision utilisateur plus récente.

## Limites de preuve

Le statut live Desktop a renvoyé `running:false`; aucune fenêtre ouverte n’a pu être capturée par le contrat live. La comparaison repose donc sur le code courant et la capture utilisateur, pas sur une observation live ni sur une identité de build confirmée. Les visuels sont des propositions de disposition, pas une validation de fidélité de la build actuelle.

Audit approfondi du 20 octobre 2026 : la suite Rust complète du binaire passe (419 réussis, 0 échec, 2 ignorés); `rustfmt --check`, `git diff --check` et la compilation diagnostique ont aussi réussi. L’audit a corrigé le recalcul, dans la même frame, du viewport, du contenu du rail et de ses menus pendant son redimensionnement. Le test de glissement part d’une largeur intermédiaire pour vérifier un déplacement réel. Bundle diagnostique courant : `7ed1be015b1a6f0e1c8e90e93bcbe7bec73160787ef0be59c30454e362b474f8`, SHA-256 exécutable `976843c02a2a813d958d42dcdf9402e69cd4c5caf417a7fd1348144d1419a516`. Il n’a pas été activé. Aucune fenêtre Desktop n’était disponible pour une vérification visuelle live.
