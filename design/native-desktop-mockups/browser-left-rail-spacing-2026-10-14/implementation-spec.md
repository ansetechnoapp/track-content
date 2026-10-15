# Spécification — marges et relance des favoris

## Texte et contrôle

| Élément | Rendu / condition |
|---|---|
| Titre | `Navigateur intégré`, inchangé |
| Rail large | `ONGLETS`, compteur, `+`, titre et adresse de chaque page; fermeture au survol ou sur sélection |
| Rail compact | Icônes, `+`, nom et adresse au survol/focus; largeur utile de la page préservée |
| `Réessayer` | Visible seulement sur une erreur de lecture récupérable; absent quand le fichier de favoris n’a pas encore été créé pendant l’initialisation normale du profil |
| Page CEF | Propriétaire de la barre d’adresse, des favoris Chromium et du contenu; aucun contrôle egui ajouté dessus |

## Espacement responsive

Les marges de page sont calculées depuis la largeur disponible avant d’ouvrir le contenu Navigateur :

| Largeur disponible | Retrait horizontal | Retrait vertical |
|---:|---:|---:|
| ≥ 1200 points | 16 points | 12 points |
| 640–1199 points | 10 points | 8 points |
| < 640 points | 6 points | 6 points |

Le rail titré garde 8 px à gauche et à droite, 10 px en haut et en bas, et 8 px entre les pages. Le rail compact garde 4 px d’inset, un espacement vertical de 5 px, et le seuil actuel de 560 px. Le viewport CEF reçoit le reste de la largeur.

## Relance des favoris

Le statut du worker a trois classes utiles : `synchronized` et `reading` ne présentent pas de relance; `stale` garde le cache valide et ne permet une reprise explicite qu’après un échec récupérable; `unavailable` ne propose la relance que si une erreur récupérable est présente. Le lecteur distingue par type l’absence initiale du fichier `Default/Bookmarks`, qui indique que le profil attend l’initialisation : le worker retente déjà périodiquement, donc aucun bouton n’est dessiné pour ce cas, même si le cache existe. L’UI consomme l’état `retry_available` du snapshot.

## Limites visuelles

La maquette large est un composite pré-code fondé sur la capture utilisateur annotée, dont le SHA de build est inconnu. Son panneau natif est redessiné; le contenu de Google est conservé depuis la capture et légèrement redimensionné pour illustrer le nouvel inset. La planche responsive montre des gabarits du rail, pas une capture du HWND CEF ni une promesse sur la taille minimale de la fenêtre Windows.
