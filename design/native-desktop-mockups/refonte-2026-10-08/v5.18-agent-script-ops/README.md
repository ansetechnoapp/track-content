# v5.18 — Scripts agents, catalogue et opérations contrôlées

Cette refonte native remplace la liste/formulaire côte à côte par un espace d’actions en trois panneaux, puis un parcours distinct de précontrôle, confirmation et résultats. Les commandes restent celles du registre natif; aucune commande libre ni progression inventée n’est ajoutée. L’écran a été implémenté et recapturé après comparaison à son code et à sa baseline.

## Maquettes

![Proposition du catalogue des scripts avec familles, actions et fiche sélectionnée; son compteur historique est 95](native/scripts-catalogue-three-pane.png)

![Revue illustrative du plan HyperFrames et confirmation Desktop désactivée tant que l’accord manque](native/scripts-preflight-desktop-approval.png)

![Suivi illustratif avec journal, annulation et sorties attendues](native/scripts-execution-and-logs-simulated.png)

La dernière vue simule l’état visuel d’une exécution. Les horodatages et lignes de journal sont fictifs; aucun script n’a été lancé et aucun résultat n’existe dans la fixture.

## Portée

Cette tranche concerne l’écran **natif** « Scripts agents ». Les interfaces métier React sous `/tools` ne sont pas redessinées. Le shell Desktop « Outils web », la WebView2 native et ses docks restent dans le périmètre général de la refonte native.

Le [relevé code–capture–maquette](implementation-notes.md) compare l’écran natif actuel et l’ancienne proposition v5. Le [manifeste de comparaison](../observations/build-current/module-scripts-current-v518-implementation-manifest.json) relie les captures avant/après et leurs empreintes; le [manifeste historique](../observations/build-current/module-scripts-current-v518-manifest.json) reste celui des anciennes maquettes.

Les valeurs de projet montrées dans les maquettes sont synthétiques. Le plan HyperFrames des propositions reste illustratif; aucun précontrôle, accord humain, run, tâche ou rendu réel n’a été créé. Le registre du build actuel contient 97 actions; la capture et les compteurs des anciennes maquettes indiquaient 95. La [baseline fraîche](../observations/build-current/module-scripts-current-v518-before.png), les [captures après implémentation](../observations/build-current/module-scripts-current-v518-implementation-manifest.json) et les notes ci-dessous séparent clairement ces états.

## Après implémentation

Le catalogue natif est maintenant réparti entre familles, actions filtrables et fiche/paramètres sélectionnés. Les étapes suivantes séparent la réponse du précontrôle, la confirmation Desktop requise pour les écritures/rendus et les résultats du moteur. Les champs `hidden` ne sont plus éditables : leur valeur est liée au projectId actif ou au défaut déclaré, puis vérifiée avec le plan avant le lancement. La confirmation d’écriture/rendu commence décochée et se réinitialise si l’action, le projet ou les paramètres changent. Un reçu tardif ne lance rien si son action, son projet ou ses entrées ne correspondent plus au plan. L’annulation reste accessible durant `queued` et `running`.

- [Catalogue après implémentation, projet actif](../observations/build-current/module-scripts-current-v518-active-final.png)
- [Catalogue projectless](../observations/build-current/module-scripts-current-v518-projectless-final.png)
- [Catalogue à 980 × 680](../observations/build-current/module-scripts-current-v518-active-narrow-final.png)
- [Capture avant implémentation](../observations/build-current/module-scripts-current-v518-before.png)
- [Manifeste, build, états et empreintes](../observations/build-current/module-scripts-current-v518-implementation-manifest.json)

Le build de diagnostic compile et ces trois états du catalogue ont été inspectés visuellement. Aucun script n’a été lancé. Le plan résolu, la confirmation, l’exécution, les erreurs et la reprise n’ont pas été actionnés ni capturés; ils restent à valider séparément. La route métier React `/tools` n’a pas été modifiée.

## Mouvement proposé — non livré dans cette tranche

- Filtrer une famille ou un script sans déplacer la page ni réinitialiser le panneau sélectionné.
- Utiliser une transition courte de 120–160 ms pour le changement de sélection et l’apparition du résultat de précontrôle; supprimer ces transitions avec « réduire les animations ».
- Afficher les changements d’état de l’exécution uniquement après les réponses du moteur natif. Ne pas interpoler un pourcentage absent des données.
- Garder une annulation immédiatement accessible pendant `queued` ou `running`, avec le texte réel sur le nettoyage avant l’arrêt complet.
- Ne jamais animer ou masquer la commande, les paramètres liés, l’accord humain ou les erreurs pendant une écriture ou un rendu.

Les changements d’étape sont immédiats dans l’implémentation actuelle. Aucune animation décorative n’a été ajoutée et l’application n’expose pas de préférence de réduction de mouvement dans cette surface; les timings ci-dessus restent une proposition, pas un comportement vérifié.
