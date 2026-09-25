# Étape 5 — Contrôle, retours et versionnement

## Contrôle après chaque génération

- Même maison, même nombre de niveaux, même pente de toit, mêmes ouvertures et même orientation.
- Les arbres-repères, le rocher, le chemin, la saison et le cadrage restent à leur place.
- Aucun nouveau personnage ou objet; les deux ouvriers gardent leurs vêtements; visages et mains non déformés.
- Le travail est visible et progressif, les matériaux sont transportés et installés, rien ne se transforme instantanément.
- Pas de coupe, texte, logo, filigrane, changement de météo, mouvement brusque ou caméra qui traverse les objets.
- Si un défaut apparaît : arrêter la chaîne; demander à l’utilisateur de noter l’observation dans `users.md` avec ses propres mots. L’agent corrige le prompt concerné à partir de cette remarque et régénère seulement ce qui doit l’être, sans reformuler l’avis de l’utilisateur.

## Retours et versionnement

- Les demandes de l’utilisateur sont consignées dans `users.md` avec leurs mots d’origine.
- L’agent modifie ce pack seulement pour réaliser une demande explicite ou une correction décidée avec l’utilisateur; les anciennes versions remplacées peuvent être repérées comme `V1`, `V2`, etc.
- Dernière mise à jour : 2026-09-25.
