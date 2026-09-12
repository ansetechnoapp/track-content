# Motion déplacé vers l’espace Outils — 11 septembre 2026

## Contexte

- Projet Track Content Studio, déplacement demandé de Motion depuis le parcours `/studio` vers l’espace `/tools`.
- La demande était accompagnée d’une capture d’écran servant de référence visuelle ; elle ne contenait pas d’instruction technique supplémentaire.

## Symptôme observé

- Motion apparaissait comme un environnement de premier niveau dans la navigation du parcours du contenu.
- `/tools` possédait déjà un dashboard et une navigation dédiés aux outils, mais Motion n’y était pas proposé.
- La capture d’audit à largeur étroite montrait l’état vide comprimé dans une colonne très fine : le texte se cassait presque mot par mot et l’inspecteur sortait de la zone visible.

## Cause confirmée

- `StudioEnvironment` et `ENVIRONMENTS` classaient Motion avec Inbox, Idée, Production, Opérations et Atlas.
- Le rendu Motion utilisait encore la surface contextuelle `motion`, distincte des surfaces `tool:*` des modules de `/tools`.
- Une règle responsive `@container` existait déjà, mais une règle plus tardive de `.motion-workspace` rétablissait trois colonnes fixes (236 px, éditeur flexible, 318 px) ; sous 1 100 px, l’éditeur ne disposait donc plus d’une largeur minimale utile.

## Résolution

- Retrait de Motion de `StudioEnvironment`, de `ENVIRONMENTS` et des navigations desktop/mobile du parcours du contenu.
- Ajout de `motion` à `StudioTool` et `TOOL_OPTIONS`, avec carte dashboard, entrée sidebar, menu mobile et rendu lazy dans `renderTool`.
- Surface contextuelle Motion passée à `tool:motion`, avec masquage du fallback quand le module est monté.
- Canonisation de l’ancien `environment=motion` vers `/tools?tool=motion` et redirection de `/v2/motion` vers le même outil.
- Sidebar V2 legacy mise à jour pour pointer vers `/tools?tool=motion`.
- Cascade responsive corrigée dans `app/globals.css` : sous 1 100 px, l’inspecteur passe sous l’éditeur ; sous 700 px, les trois panneaux s’empilent et la bibliothèque garde une hauteur défilable. L’état vide Motion reçoit aussi une taille de texte lisible.

## Prévention

- Toute nouvelle surface de préparation vidéo doit être ajoutée à `StudioTool` et `TOOL_OPTIONS`, jamais à `ENVIRONMENTS`.
- Les modules de `/tools` doivent utiliser une surface contextuelle `tool:<clé>` afin d’éviter les actions en double pendant le chargement lazy.
- Conserver la canonisation des anciennes URLs afin de ne pas perdre le projet actif ni les identifiants de contexte.
- Après toute modification d’un workspace embarqué, contrôler la cascade finale : aucune grille à colonnes fixes ne doit réapparaître après une règle `@container`, et le seuil le plus étroit doit préserver une colonne de lecture exploitable.

## Validation

- `pnpm typecheck` : réussi.
- `pnpm exec eslint app/components/unified-studio-shell.tsx app/components/motion-studio.tsx app/components/v2-sidebar.tsx app/features/studio/studio-session.ts app/v2/motion/page.tsx tests/studio-navigation-contract.test.mjs tests/studio-session.test.ts` : réussi.
- `pnpm build` : réussi ; les routes `/tools` et `/v2/motion` sont générées.
- `node --experimental-strip-types --test tests/studio-session.test.ts` : 7/7 tests réussis, dont la canonisation de Motion.
- `node --experimental-strip-types --test tests/studio-navigation-contract.test.mjs` : 33/33 tests réussis, dont le contrat responsive ajouté pour Motion.
- Navigateur local : `/tools` affiche les sept outils, Motion est visible dans la sidebar et le dashboard ; `/tools?projectId=montage-a-b-1788902611094&tool=motion` affiche la barre d’actions Motion, la bibliothèque et l’état vide sans erreur console après rechargement.
- `/v2/motion?projectId=legacy-motion-project` redirige vers `/tools?projectId=legacy-motion-project&tool=motion`.
- Contrôle de compilation après correction : typecheck, lint ciblé et build réussis ; les seuils CSS `1 100 px` et `700 px` empêchent désormais l’éditeur d’être comprimé par l’inspecteur.

## Limites / risques

- Le contrat complet `studio-navigation-contract` conserve un échec préexistant sur le sélecteur de projets : il attend encore `highlightedProjectId` alors que le composant utilise `resolvedHighlightedProjectId`. Les 31 autres contrats passent ; cet écart est hors du déplacement de Motion.
- La validation navigateur est locale et ne publie aucun changement ; le contrôle de largeur étroite repose sur les seuils CSS et doit rester couvert lors des prochains audits visuels.
