# Spécification — dossier site content et ajout natif

## Page et état de référence

- Page native : **Sites et médias**, carte **Sites favoris** sous **Recherche de médias**.
- La capture utilisateur d’origine montre le gestionnaire Chromium dans le panneau droit. Le framebuffer diagnostique antérieur [`post-build-synthetic-routed/sites-favorites-1919x1018.png`](post-build-synthetic-routed/sites-favorites-1919x1018.png) montre l’état avant le filtrage par dossier. La capture mise à jour [`post-build-synthetic-routed/sites-favorites-site-content-protocol5-r2-20261020.png`](post-build-synthetic-routed/sites-favorites-site-content-protocol5-r2-20261020.png) montre la carte implémentée avec cinq liens synthétiques et le chemin demandé.
- L’inspection en lecture seule du profil CEF local trouve un dossier `Track Content` avec cinq favoris sous `bookmark_bar`, et aucun enfant sous `other`. Les écrans [`proposal-folder-setup.png`](proposal-folder-setup.png), [`proposal-site-content.png`](proposal-site-content.png) et [`proposal-add-url.png`](proposal-add-url.png) montrent respectivement la reprise initiale, la liste synchronisée et le formulaire ouvert.
- L’image de proposition conserve les commandes et le shell observés. Elle montre le résultat après migration dans l’état liste; le profil de la capture de référence reste synthétique.

## Composition et libellés

- La carte garde **Sites favoris**, les tuiles d’URL, **Ouvrir** et **Gérer les favoris**.
- Ajouter **Ajouter une URL** dans l’en-tête et afficher le chemin `Autres favoris → site content` dans l’état synchronisé.
- Le formulaire présente **Nom du site (facultatif)**, **URL**, **Enregistrer** et **Annuler**. Un nom vide utilise le nom d’hôte de l’adresse saisie.
- Si le dossier n’existe pas, afficher le nombre de favoris de l’ancien dossier `Track Content` qui seront repris. Ne pas présenter ces entrées comme déjà synchronisées avec le dossier cible.
- Conserver la mise en grille des sites, l’ordre du navigateur et le défilement existant. Sur une largeur étroite, les tuiles restent sur une colonne et le formulaire peut passer sur plusieurs lignes.

## Autorité et mutations

- Source de la liste : uniquement les URL HTTP/HTTPS dans le dossier `site content`, enfant de la racine Chromium `other` (libellé **Autres favoris** dans l’interface française). Parcourir les sous-dossiers de ce dossier dans l’ordre du navigateur.
- La lecture périodique de `Default/Bookmarks` et son dernier cache valide restent dans `bookmarks::SyncController`. Une erreur conserve le dernier arbre valide et propose **Réessayer**.
- **Gérer les favoris** ouvre `chrome://bookmarks/` dans le CEF existant et demande à l’API Chromium de préparer le dossier.
- **Enregistrer** valide puis normalise l’URL HTTP/HTTPS, ouvre le gestionnaire Chromium dans le profil `default`, et demande à `chrome.bookmarks` de créer le favori sous `other/site content`. Après confirmation, la lecture du profil est relancée et l’écran revient à **Sites et médias**.
- À la première préparation, si le dossier cible manque, reprendre l’ancien dossier `Track Content` de `bookmark_bar` ou de `other` en le déplaçant et le renommant. Si `site content` existe déjà, réunir les enfants de l’ancien dossier dans celui-ci. Les favoris et sous-dossiers restent dans le modèle Chromium. S’il n’existe pas d’ancien dossier, créer `site content` sous `other`. Aucun fichier `Bookmarks` n’est écrit directement par Track Content.
- Les modifications, déplacements et suppressions continuent dans Chromium; l’interface native permet l’ajout et la consultation, sans deuxième liste persistée.

## États importants

- **Dossier à préparer** : dossier cible absent; annoncer l’ancien dossier trouvé et la reprise prévue. **Gérer les favoris** ou **Enregistrer** prépare le dossier.
- **Lecture** : message de lecture sans valeurs fictives.
- **Synchronisé** : chemin et nombre des URL visibles, avec les boutons **Ouvrir**.
- **Formulaire** : nom facultatif et URL; refuser une URL vide, invalide, avec identifiants intégrés, une URL non HTTP/HTTPS ou un nom de plus de 80 caractères.
- **Ajout en cours** : verrouiller une seconde soumission, afficher le statut, attendre le reçu Chromium.
- **Ajout confirmé** : afficher le résultat et relancer la lecture; le nouveau favori apparaît quand le fichier du profil reflète l’écriture.
- **Échec ou lecture périmée** : conserver les valeurs saisies et le dernier arbre valide; montrer l’erreur et les actions de reprise disponibles.
- **Dossier vide** : expliquer qu’aucune URL HTTP/HTTPS ne se trouve dans `site content`; garder les actions d’ajout et de gestion.

## Comparaison code / capture / proposition

- Avant ce changement, le code et la première capture post-build présentaient la liste obtenue en aplatissant tous les favoris CEF. Le code courant limite la source au dossier nommé par l’utilisateur et rend sa hiérarchie visible; la capture protocole 5 le montre avec des données synthétiques.
- Le bouton **Ajouter une URL** et le formulaire sont des changements fonctionnels demandés par l’utilisateur. Les autres contrôles et la disposition principale restent ceux de la carte existante.
- Le profil de production contient le dossier historique sous la barre de favoris. Le nouvel état « Dossier à préparer » rend ce cas visible; la liste de cinq liens de la proposition représente l’état après migration Chromium.
