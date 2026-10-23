# Spécification — 12 frames par scène

## Intention

Chaque scène possède exactement 12 frames de conception indépendantes, ordonnées de 1 à 12. Une révision, une correction ou une nouvelle version d’une frame n’ajoute pas une frame au quota. Les cartes restent affichées dans le panneau existant avec son réglage de densité 1/6/12.

## Libellés et hiérarchie

- En-tête de scène : `12 / 12 frames` lorsque la scène est complète; `n / 12 frames` autrement.
- L’aide de contrôle existante continue d’expliquer que `Cartes par ligne` règle la densité responsive. Elle ne décrit pas le quota.
- L’état global incomplet nomme la scène, le total présent et le nombre manquant. Le bouton de validation reste désactivé et son infobulle présente cette cause.
- Une séquence complète utilise les rangs 1 à 12, sans rang manquant ni rang surnuméraire.

## Correspondance commande / comportement

| Contrôle ou donnée | Comportement |
|---|---|
| Carte de frame | Sélectionne la révision courante et conserve la navigation existante vers **Frame sélectionnée**. |
| Boutons v1…vN | Sélectionnent des révisions de la même frame; elles ne sont pas comptées comme des cartes distinctes. |
| `Cartes par ligne` | Garde les options existantes 1/6/12 et la réduction responsive. |
| Validation de planche | Exige 12 frames distinctes sur chacune des scènes, plus les gardes déjà présentes pour fichiers et corrections ouvertes. |
| Présentation par agent | Accepte les nouveaux rangs 1 à 12; une révision existante conserve son rang. |

## Éléments conservés

Projet actif, titre et ordre des scènes, sélection de frame/révision, stockage des médias, historique immuable des versions, commentaires et corrections, approbation humaine, layouts 1/6/12, navigation et scroll.

## État vide ou partiel

N’inventer aucune vignette ni image de remplissage. Afficher les cartes réellement enregistrées et un compteur de complétude. En l’absence d’image, conserver l’état actuel **Image en préparation**. Aucun projet n’est modifié automatiquement pour ajouter des frames.
