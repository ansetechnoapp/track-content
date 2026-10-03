# Brouillons `users.md` conservés dans Desktop — 3 octobre 2026

## Faits observés

- L’écran natif ne gardait qu’un seul champ `dossier_users_draft`.
- Choisir l’onglet `users.md` le remplaçait par le texte enregistré, même si l’utilisateur venait de le modifier.
- Ouvrir un autre dossier rechargeait également son `users.md` dans le même champ; un retour au premier dossier ne restaurait pas la saisie locale.
- La sauvegarde existante compare l’empreinte SHA-256 et protège déjà contre l’écrasement d’une modification distante.

## Cause confirmée

Les événements de changement d’onglet et `open_dossier` assignaient tous deux le contenu enregistré à un unique brouillon global. Il n’existait ni cache par dossier ni confirmation avant le rechargement manuel.

## Résolution appliquée au code source

- Ajout d’un cache des brouillons `users.md` indexé par identifiant de dossier. Changer d’onglet conserve la saisie dans le champ actif; changer de dossier met la saisie courante en cache et restaure celle du dossier cible.
- L’action explicite « Recharger la version enregistrée » compare le brouillon au document affiché. Si le texte diffère, l’interface demande confirmation; seule la confirmation remplace le brouillon du dossier visé, et les autres brouillons restent en cache.
- Ajout de tests unitaires purs sur les transitions entre dossiers, la détection d’une modification et le rechargement confirmé.

## Prévention

- Toute nouvelle navigation Dossiers doit passer par le cache de brouillons plutôt que recharger directement `users.md`.
- Un rechargement doit rester une action explicite et avertir avant d’effacer un brouillon différent. Les sauvegardes continuent d’utiliser le contrôle SHA-256 existant.

## Validation

- Revue statique du chemin de changement d’onglet/dossier et du parcours de rechargement; tests unitaires ajoutés mais non exécutés, le bail de validation Cargo étant réservé à un autre agent.
- Aucun contrôle visuel GUI ni build du paquet effectué pour ce correctif.

## Limite

Le cache des brouillons est en mémoire pendant la session Desktop. Les changements de dossier et d’onglet les conservent; une fermeture du processus avant sauvegarde n’est pas couverte par cette correction.
