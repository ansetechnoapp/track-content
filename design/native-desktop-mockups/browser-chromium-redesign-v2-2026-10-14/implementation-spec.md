# Spécification visuelle — Navigateur Chromium V2

**État : proposition pré-code, en attente de validation.**

## Cadre

- Écran natif Navigateur (Screen::Browser), fenêtre Windows de Track Content Desktop.
- Profil observé : deux onglets Google, premier onglet actif.
- Le CEF conserve le rendu et les commandes Web.
- La V2 ne modifie aucun comportement de navigation.

## Composition

1. Garder la barre de titre Windows.
2. Créer sous celle-ci un rail gauche pleine hauteur, de l’ordre de 240 à 260 points à la taille de référence. Il contient la marque existante, « Navigateur », l’étiquette « CHROMIUM INTÉGRÉ », le titre « ONGLETS », le compteur 02, le bouton « + Nouvel onglet » et les deux pages.
3. Représenter chaque page comme une carte distincte suffisamment haute pour lire le titre et l’hôte. Afficher l’icône générique déjà utilisée par le rail, pas un favicon Google inventé.
4. Traiter l’onglet sélectionné avec trois indices cohérents : surface cobalt, texte blanc et mince repère corail. Garder la page inactive sur une surface sombre distincte et lisible. Afficher × seulement sur la carte sélectionnée dans l’état statique de la maquette.
5. Réserver la zone principale au contexte Flow et à la page. Aligner « FLOW », « PROJET CIBLE », « Une minute pour commencer », les commandes média désactivées, « Favoris » et le bouton de retour sur une barre compacte.
6. Garder l’enfant CEF en dessous avec son omnibox, ses commandes, sa barre de favoris et son contenu Web.
7. Limiter le bandeau ambre contenant les deux avertissements à la zone principale; garder le bouton « Fermer ».

## Correspondance avec les capacités actuelles

| Maquette | Capacité existante |
|---|---|
| Deux cartes « Google » et « google.com » | Titre et adresse de chaque page |
| Style distinct de la page active | Sélection d’une page |
| Bouton « + Nouvel onglet » | Création d’une page d’accueil |
| × sur la page sélectionnée | Fermeture de la page |
| Poignée de séparation | Redimensionnement du rail |
| En-tête Flow | Contexte du projet et commandes Flow |
| Barre Web blanche | Surface CEF existante |
| Avertissements ambre et bouton Fermer | Messages existants et action de fermeture |

Ne pas ajouter de regroupement, épinglage, recherche, profils, favicons par site, commandes Chromium personnalisées ou états fictifs. La réduction du rail reste celle déjà prévue par les seuils de largeur; la maquette ne suppose pas une nouvelle commande manuelle.

## Direction visuelle

| Rôle | Valeur de référence approximative |
|---|---|
| Rail | Bleu encre, autour de #11213A |
| Page sélectionnée | Cobalt, autour de #1764E8 |
| Repère actif | Corail, autour de #FF806F |
| Surface principale | Porcelaine, autour de #F8FAFC |
| Texte du rail | Blanc cassé et bleu-gris clair |
| Avertissements | Ambre pâle et texte ambre foncé |
| Marque / indicateur Flow | Vert existant |

Les valeurs illustrent le rendu imagegen; elles ne sont pas des tokens finaux.

## État de validation

La capture réelle et la V1 sont conservées dans le dossier de la première exploration. Cette V2 corrige explicitement son défaut de composition. La maquette n’a pas été implémentée et aucun test n’a été lancé.
