# Sélecteur global — correction fonctionnelle

Le Navigateur plein écran masquait la barre globale dans `shell_ui.rs::top_toolbar`. La capture live `browser-before.png` du binaire debug présent le 23 octobre confirme cette absence; `home-header-reference.png` montre le composant existant dans Accueil. Les contrôles visibles correspondent aux branches de rendu actuelles. L’identité exacte de compilation du binaire antérieur n’est pas exposée : cette comparaison qualifie le comportement observé, pas son empreinte source complète.

La maquette `browser-proposal.png` compose ces captures à 1280 × 820 : conserver la barre de titre et le Navigateur, ajouter au-dessus du contenu une rangée avec **Espace** puis le sélecteur global existant (270 points). Revue image/code/captures effectuée avant modification : les deux commandes sont réutilisées; les contrôles du navigateur restent identiques et le canevas perd uniquement la hauteur de cette rangée. Aucun nouvel état métier fictif. Les autres surfaces conservent leur présentation.

Le sélecteur appelle la même activation contrôlée que les autres écrans. Son popup masque temporairement l’enfant CEF pour rester accessible. Les pages externes gardent leur navigation; le contexte Track Content gouverne le projet cible des imports.

La validation visuelle du nouveau binaire, les changements rapides A→B→A et le retour aux WebViews restent à réaliser après compilation sous le bail partagé. L’utilisateur a choisi de laisser terminer le build CEF et de différer cette validation.
