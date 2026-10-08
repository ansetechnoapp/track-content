# v5.18 — Scripts agents, catalogue et opérations contrôlées

Cette proposition remplace la liste/formulaire côte à côte par un espace d’actions en trois panneaux, puis un parcours distinct de précontrôle, confirmation et résultats. Les commandes restent celles du registre natif; aucune commande libre ni progression inventée n’est ajoutée.

## Maquettes

![Catalogue des 95 scripts autorisés, avec familles, actions et fiche sélectionnée](native/scripts-catalogue-three-pane.png)

![Revue illustrative du plan HyperFrames et confirmation Desktop désactivée tant que l’accord manque](native/scripts-preflight-desktop-approval.png)

![Suivi illustratif avec journal, annulation et sorties attendues](native/scripts-execution-and-logs-simulated.png)

La dernière vue simule l’état visuel d’une exécution. Les horodatages et lignes de journal sont fictifs; aucun script n’a été lancé et aucun résultat n’existe dans la fixture.

## Portée

Cette tranche concerne l’écran **natif** « Scripts agents ». Les interfaces métier React sous `/tools` ne sont pas redessinées. Le shell Desktop « Outils web », la WebView2 native et ses docks restent dans le périmètre général de la refonte native.

Le [relevé code–capture–maquette](implementation-notes.md) compare l’écran natif actuel et l’ancienne proposition v5. Le [manifeste](../observations/build-current/module-scripts-current-v518-manifest.json) relie la capture du binaire actuel et les PNG par leurs empreintes.

Les valeurs de projet montrées dans les maquettes sont synthétiques. Le plan HyperFrames est une représentation d’exemple; aucun précontrôle, accord humain, run, tâche ou rendu n’a été créé. Les maquettes n’ont pas encore reçu la revue utilisateur nécessaire avant toute implémentation.

## Mouvement proposé

- Filtrer une famille ou un script sans déplacer la page ni réinitialiser le panneau sélectionné.
- Utiliser une transition courte de 120–160 ms pour le changement de sélection et l’apparition du résultat de précontrôle; supprimer ces transitions avec « réduire les animations ».
- Afficher les changements d’état de l’exécution uniquement après les réponses du moteur natif. Ne pas interpoler un pourcentage absent des données.
- Garder une annulation immédiatement accessible pendant `queued` ou `running`, avec le texte réel sur le nettoyage avant l’arrêt complet.
- Ne jamais animer ou masquer la commande, les paramètres liés, l’accord humain ou les erreurs pendant une écriture ou un rendu.
