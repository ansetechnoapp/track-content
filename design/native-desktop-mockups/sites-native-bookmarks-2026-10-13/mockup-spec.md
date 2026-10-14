# Spécification — confier les favoris à Chromium

## État observé avant code

- Surface : écran **Sites et médias**, panneau droit **Navigateur**, thème clair, 1920 × 1058.
- La capture de référence vient du build `gui-diagnostics` du 12 octobre et concorde avec `src/sites.rs::compact_browser_ui`; le dock est ouvert et la page enfant CEF n’est pas initialisée.
- Dans cet état, la capture montre le sélecteur local, l’étoile, **Gérer**, **Ouvrir**, retour/avance/rechargement, adresse et **Aller**. Les contrôles Flow ne sont pas visibles dans cette image; leur maintien est une exigence explicite du plan.

## Proposition corrigée

- Retirer du shell la liste déroulante de favoris, l’étoile et la fenêtre **Gérer**.
- Ajouter **Favoris**, qui navigue vers le gestionnaire natif `chrome://bookmarks/` dans la vue CEF existante. Une adresse vide suivie de **Ouvrir** ou **Aller** demande cette page.
- Conserver **Ouvrir**, retour, avance, rechargement, adresse, **Aller**, ainsi que **Sélectionner les médias**, **Importer (N)** et **Choisir un projet**.
- Montrer la fixture sans projet et la page interne : les commandes Flow sont désactivées et le dock affiche son message de page HTTP/HTTPS indisponible.
- La zone du gestionnaire reste neutre dans le mockup. Le contenu `chrome://bookmarks/` n’est pas redessiné; une capture séparée montre la page produite par le CEF installé.

## Revue du mockup

- Une première proposition V1 omettait les commandes Flow. Elle est gardée comme exploration rejetée; la proposition principale les inclut avec le libellé de synchronisation final.
- Revue code/capture : la proposition correspond aux commandes et libellés du dock. Le statut décrit le dernier fichier persistant lu; il ne prétend pas confirmer un changement encore en mémoire dans Chromium.
- La référence avant code et la proposition ont la même taille. Les captures après code à 1920 × 1058 et 1280 × 820 confirment le dock compact, le statut d’arbre vide, le désactivé Flow et l’avertissement du gestionnaire interne.
- Les captures du shell ne contiennent pas les pixels de la fenêtre enfant CEF. Les captures DevTools de la page CEF 500 × 600 et 1280 × 820 sont séparées; leurs pixels transparents ne prouvent pas la couleur du fond natif. À 500 px, le texte d’accueil Chromium est tronqué horizontalement; l’agrandissement du panneau fournit plus de largeur. Le rendu composite, la saisie et le focus ne sont pas prouvés par ces images.
- Le [snapshot d’état périmé](post-build-2026-10-13/sites-bookmarks-dock-stale-last-valid-1920x1058.png) montre le dernier arbre valide maintenu, l’erreur de fichier absent et la commande **Réessayer**. Le harnais a écrit cette image, puis a expiré après 45 secondes pendant l’attente de fermeture des seuls processus CEF de profil temporaire; ils ont été arrêtés après vérification du chemin de profil.
- Le texte d’accueil Chromium vide cite l’étoile de la barre d’adresse, absente du dock compact. Après ouverture du menu natif, l’arbre d’accessibilité CEF expose **Add new bookmark**, **Add new folder**, **Import bookmarks** et **Export bookmarks**. La capture de page ne composant pas la fenêtre du menu, les rôles/noms d’accessibilité confirment les commandes; leur rendu visuel natif reste non capturé.

## Contrôle runtime

- CEF 154.0.34 / Chromium 154.0.8037.98 expose `chrome.bookmarks` et `chrome.bookmarkManagerPrivate` sur la page native.
- Dans un profil synthétique, le test API a ajouté un favori, modifié son nom, déplacé le favori dans un dossier, supprimé le dossier et une autre entrée, puis confirmé un arbre `Other bookmarks` vide dans le fichier persistant.
- Le scénario de migration Desktop a transféré deux favoris en ordre, repris un journal interrompu sans doublons et confirmé que le cache suivait une suppression. La reprise n’a pas restauré le dossier supprimé.
- Aucun profil de navigation réel n’a été ouvert ou modifié.
