# Refonte de l’interface Transitions CapCut — 5 septembre 2026

## Contexte

- Refonte réelle de l’outil de contrôle des transitions CapCut après comparaison avec la maquette visuelle.
- Objectif : ne pas présenter l’outil comme un éditeur de montage général, conserver toutes les fonctions existantes et rendre la preuve d’audit visible dès le début.

## Symptôme observé

- Le libellé « Contrôle CapCut » et le titre « Piloter le montage avec preuve » étaient trop larges.
- Les garde-fous de l’écriture et le détail du raccord sélectionné étaient séparés dans une page longue.
- Après les premières corrections, l’inspecteur restait imbriqué dans la timeline et mélangeait détail, actions et garde-fous ; il ne reproduisait pas la colonne droite de la maquette validée.
- Les aperçus avant/après étaient des substituts graphiques alors que les médias et leurs positions source existent dans le brouillon CapCut.

## Cause confirmée

- `unified-studio-shell.tsx` nommait l’outil avec un vocabulaire général de montage.
- `capcut-control-room.tsx` affichait les métriques et la timeline sans inspecteur latéral dédié.
- Le moteur d’audit et les opérations backend étaient déjà séparés de la présentation.
- Le processus du service local sur le port 8789 était antérieur au nouveau code et ne se rechargeait pas automatiquement, contrairement à l’interface Vinext.

## Résolution

- Renommage en « Transitions CapCut » avec le détail « Auditer et appliquer les transitions ».
- Nouveau titre : « Analyser les transitions avec preuve. »
- Remplacement du résumé générique par quatre garde-fous dérivés de l’audit réel : CapCut, miroirs, pistes et raccords/transitions.
- Ajout d’un inspecteur contextuel de transition avec navigation précédent/suivant.
- Reconstruction de la colonne droite en trois zones distinctes : inspecteur du raccord, actions contrôlées et activité locale.
- L’inspecteur montre maintenant les données réelles du raccord, les pistes concernées, la confiance, une remarque locale repliable et les plans avant/après.
- Ajout de `/api/capcut/control/preview` : le service résout le média et le timecode source du raccord puis extrait localement une image JPEG avec FFmpeg. Aucun média n’est envoyé dans le cloud.
- Ajout d’une fermeture/réouverture de l’inspecteur et d’une confirmation secondaire pour l’action destructive, sans supprimer les confirmations backend existantes.
- Ajout d’un sous-résumé timeline conservant segments, durée et fps.
- Ajout des règles responsive pour la grille et la timeline sans modifier les handlers, endpoints, templates, backups ou restaurations.
- Ajout d’un test contractuel empêchant le retour du vocabulaire « Piloter le montage ».

## Prévention

- Toute évolution de cette vue doit rester limitée à l’audit, la sélection, la recommandation et l’écriture contrôlée des transitions.
- Les états visuels doivent toujours provenir de l’audit : ne pas afficher « prêt » si les pistes ne sont pas alignées ou si CapCut est ouvert.
- Ne pas inventer de vignettes vidéo dans l’inspecteur : utiliser uniquement des médias locaux réellement disponibles.
- Conserver les vérifications backend même si la présentation est refondue.

## Validation

- `pnpm typecheck` : réussi.
- Lint ciblé : réussi.
- `pnpm test` : build réussi, 122 tests réussis.
- Navigateur local : le studio rend « Transitions CapCut » et « Analyser les transitions avec preuve. ».
- Audit réel : projet CapCut détecté, 4 miroirs synchronisés, 3 pistes détectées, 11 raccords, 0 transition, écriture correctement bloquée par l’état non aligné.
- Interaction réelle : bouton « Suivant » → inspecteur mis à jour sur `Raccord 02` et les deux images avant/après sont rechargées.
- Aperçus réels : l’API a renvoyé un JPEG valide de 81 077 octets ; dans le navigateur, les deux images mesurent 360×640 et aucune image n’est cassée.
- Navigateur : une colonne droite unique est rendue, aucun overlay d’erreur et aucune erreur capturée.

## Vérification complémentaire après retour utilisateur

- Les captures renvoyées ensuite ne représentaient pas toutes le même état : la capture 3 conserve l’ancien titre « Piloter le montage avec preuve », tandis que la capture 2 est une maquette conceptuelle et la capture 1 une cible visuelle plus complète.
- Vérification reproductible sur `http://localhost:3100/studio?environment=tools&projectId=maquette-maison-luxe-60s&tool=capcut` : le rendu réel affiche `Transitions CapCut`, `TRANSITIONS CAPCUT / LOCAL`, `Analyser les transitions avec preuve`, l’inspecteur et les 11 raccords sélectionnables.
- Le build de production a été régénéré avec `pnpm build` après cette vérification. Si l’écran ancien persiste, le navigateur ou le serveur utilisé n’exécute pas ce build local et doit être rechargé/redémarré sur la route ci-dessus.
- Refonte poursuivie : la page active utilise maintenant une hiérarchie de dashboard dédiée, quatre garde-fous avec actions, une timeline cadrée par le temps, un inspecteur latéral avec actions contrôlées et un panneau séparé pour les templates locaux.
- Inspecteur complété : navigation précédent/suivant, position, type, durée de transition, confiance d’audit, pistes, remarque locale et vraies images avant/après issues des médias CapCut.
- Validation après refonte : `pnpm test` réussit avec 122 tests sur 122 ; lint ciblé et typecheck réussissent ; le navigateur local affiche la nouvelle colonne droite sans erreur.

## Limites / risques

- La vérification navigateur a été faite sur une instance locale de développement avec le service CapCut local autorisé sur le port 8789.
- Le projet observé contient 3 pistes, donc le bouton d’écriture reste volontairement bloqué ; ce blocage est une preuve de garde-fou, pas une régression.
