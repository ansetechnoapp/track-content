# Spécification — garder Chromium visible pendant le choix d’une session

## État et sources

- Demande du 14 octobre 2026 : implémenter l’écran Navigateur de la capture utilisateur et corriger le problème visible dans la vidéo lors du choix d’une autre session.
- L’écran fermé de référence est la capture utilisateur 1280 × 820; son build n’est pas identifié. La V4 compacte existante est la maquette de fidélité pour les lignes de pages : 38 px, icône 21 px, badge 10 px, repère corail actif, titre sur une ligne et actions seulement sur l’actif.
- La vidéo montre un menu large avec **Personnel**, **Travail**, **Renommer** et **+ Nouvelle session**. À 8,5 s, le menu est visible mais toute la surface CEF est masquée. Une page locale réapparaît après fermeture du menu.
- Le défaut venait du masquage de CEF lorsque le menu personnalisé du rail était ouvert, ajouté pour contourner son chevauchement avec l’enfant Win32. `BrowserTabRail::show_impl` borne désormais l’overlay au rail en mode large et à l’avant de la poignée dans le dock. `sites.rs::sync_browser` consulte `should_hide_viewport_for_overlay()`: le menu du rail large ne masque plus CEF; le flyout compact continue de le masquer pendant son chevauchement.
- **État de validation :** le diff est formaté et `git diff --check` passe. Le build diagnostique n’a pas démarré : le planificateur exige 8 Gio libres en plus des 3 Gio réservés au build, tandis que le fixture `browser-multi-session-fixture` est actif. Aucune capture live post-build de l’état ouvert n’est disponible; la vérification visuelle interactive de la sélection reste à faire.

## Changement de présentation

1. En mode large, borner le contenu du menu au rail (et avant la poignée de redimensionnement dans le dock). Garder l’ordre et les libellés actuels : session active, autres sessions, **Renommer** sur la session active, **+ Nouvelle session**.
2. L’ouverture de ce menu ne masque plus la vue Chromium lorsque le menu tient dans le rail. Le contenu Chromium reste à la même position et conserve sa page.
3. En mode compact, garder le flyout actuel et masquer temporairement CEF tant que ce flyout chevauche son HWND. Sa sélection ou fermeture rend le même viewport visible.
4. Sélectionner une session garde le contrat actuel : activer sa dernière page, ou ouvrir la page d’accueil dans ce contexte si aucune page n’existe. Les profils Chromium restent isolés et persistants.
5. La capture utilisateur, sélecteur fermé, reste la référence du rendu principal. Les pages et les contrôles sous le menu se décalent dans le flux du rail; ils ne sont pas recouverts.

## Contrôles et comportement conservés

| Contrôle | Action actuelle |
|---|---|
| Sélecteur de session | Affiche la session active et ouvre la liste |
| Nom de session | Active cette session |
| **Renommer** | Ouvre l’éditeur du nom pour la session active |
| **+ Nouvelle session** | Ouvre l’éditeur de création |
| **ONGLETS**, compteur et **+** | Restent sous le menu; le bouton ajoute une page à la session active |
| Ligne de page | Active sa page et sa session |
| Chromium | Garde son adresse et ses interactions tant que son HWND reste visible |

## Revue obligatoire après implémentation

- Comparer la capture post-build **Screen::Browser** à la capture utilisateur et à la maquette V4 : libellés, lignes 38 px, badges, sélection, en-tête, page CEF et bandeau inférieur.
- Ouvrir le menu en mode large : le fond Chromium et la page restent visibles; aucun contrôle ne passe sous le HWND CEF; les pages restent accessibles sous la liste.
- Choisir **Personnel** puis **Travail** avec deux pages sur la fixture loopback : la page attendue s’active et le rail suit la session. Vérifier les pixels et l’identité `session_id`.
- En rail compact, vérifier que le masque temporaire reste actif seulement pendant que le flyout recouvre la vue, puis que le même HWND/page revient après sélection ou fermeture.
- Ne pas utiliser de compte Google réel ni toucher au profil CEF utilisateur pour cette qualification.
