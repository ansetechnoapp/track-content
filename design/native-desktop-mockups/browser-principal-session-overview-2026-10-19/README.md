# Vue « Principal » pour les sessions du Navigateur — 19 octobre 2026

Proposition ciblée pour ajouter une vue globale sans transformer **Principal** en profil Chromium. La capture utilisateur et la comparaison code/capture sont consignées dans [`implementation-spec.md`](implementation-spec.md).

## Maquettes proposées

- [Choix de session avec l’entrée Principal](proposed-session-choice.png)
- [Principal avec tous les onglets regroupés par session](proposed-principal-overview.png)
- [Capture utilisateur de référence](baseline-user.png)

Les pages et les nombres dans les deux propositions sont synthétiques. La capture de référence fournie par l’utilisateur reste intacte.

## État de vérification

Le code courant filtre déjà la liste selon la session active. La capture jointe montre le même état avec **Recherche B-roll** sélectionnée. Aucun Desktop n’étant disponible via le contrôle live (`running:false`), le hash de build de la capture n’est pas connu et l’état du CEF réel n’a pas pu être observé.

Le comportement est implémenté dans `src/sites/browser_tab_rail.rs`. L’audit approfondi a confirmé que la vue compacte garde des dossiers repliables et identifiables et que les menus d’onglet se ferment après un changement qui pourrait masquer leur page. Il a corrigé le calcul du viewport, du contenu et des menus du rail pendant le glissement du séparateur. La suite Rust complète passe (419 réussis, 0 échec, 2 ignorés); `rustfmt --check`, `git diff --check` et la compilation diagnostique ont réussi. Bundle courant `7ed1be015b1a6f0e1c8e90e93bcbe7bec73160787ef0be59c30454e362b474f8` (exécutable SHA-256 `976843c02a2a813d958d42dcdf9402e69cd4c5caf417a7fd1348144d1419a516`). Le bundle n’a pas été activé.

Ces visuels restent des propositions déterministes, pas une capture de l’implémentation compilée. Aucun Desktop n’étant actif, la fidélité dans la fenêtre native et le rendu réel du CEF restent à confirmer. Voir la spécification pour les comportements, modules propriétaires et limites d’observation.
