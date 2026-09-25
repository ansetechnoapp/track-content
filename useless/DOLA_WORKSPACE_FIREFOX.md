# Espace Dola multi-comptes

## Décision

Le projet utilisera une seule fenêtre Firefox avec un onglet-conteneur par
compte Dola :

```text
Une fenêtre Firefox
├── Dola 01  → compte Google/Dola 01
├── Dola 02  → compte Google/Dola 02
├── Dola 03  → compte Google/Dola 03
└── Dola 04  → compte Google/Dola 04
```

Les conteneurs Firefox isolent les cookies et les données de site entre les
onglets. Il est donc possible de connecter plusieurs comptes au même site dans
une seule fenêtre. La connexion Google est effectuée manuellement une fois
dans chaque conteneur ; la session reste ensuite dans le profil Firefox
normal, hors navigation privée.

## Mise en place

1. Installer Firefox depuis le site officiel Mozilla.
2. Installer l’extension officielle **Firefox Multi-Account Containers**.
3. Créer les conteneurs `Dola 01`, `Dola 02`, etc.
4. Ouvrir `https://www.dola.com/chat/` dans un nouvel onglet-conteneur pour
   chaque compte.
5. Se connecter manuellement avec le compte Google Dola correspondant.
6. Épingler les onglets Dola pour retrouver l’espace rapidement.

À chaque démarrage suivant, rouvrir les onglets épinglés dans leurs conteneurs.
Ne pas utiliser la navigation privée, qui n’est pas adaptée à une session
persistante.

## Pourquoi Firefox plutôt qu’un navigateur intégré personnalisé ?

Un conteneur Firefox est un onglet normal avec une isolation de cookies. Il
préserve donc le parcours de connexion Google classique. Une application qui
intégrerait Google dans un navigateur contrôlé par elle pourrait rencontrer
le blocage `disallowed_useragent` prévu par les règles OAuth de Google.

## Automatisation autorisée autour de cet espace

Track / Content pourra automatiser localement :

- la préparation des prompts et du storyboard ;
- le classement des images sources et des clips récupérés manuellement ;
- la validation technique des fichiers ;
- la préparation du pack destiné au montage final dans CapCut.

L’espace ne doit pas automatiser les connexions, contourner un CAPTCHA, lire
les cookies, cliquer automatiquement sur Générer ou faire tourner les comptes
pour multiplier une limite de crédits. Une automatisation de génération ne sera
envisagée que si Dola fournit une API officielle ou une autorisation explicite.
