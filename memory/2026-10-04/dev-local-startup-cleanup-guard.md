# Garde de nettoyage au démarrage dans dev-local

- **Contexte** : audit de qualité de Track Content, script superviseur local `tools/dev-local.mjs`, 4 octobre 2026.
- **Symptôme observé** : le lint global échouait sur six références à `terminateProcessTree`, nom absent du script après le remplacement de l’import par `terminateOwnedProcessTree`.
- **Cause confirmée** : un changement partagé avait renommé le helper et l’avait rendu asynchrone, mais trois branches d’échec de démarrage utilisaient encore l’ancien nom. Ces branches appelaient ensuite `process.exit(1)` sans attendre le nettoyage des enfants possédés.
- **Résolution** : ajout de `terminateOwnedChildren`, qui attend en parallèle l’arrêt des seuls enfants lancés par cette session, signale si leur arrêt n’est pas confirmé et termine ensuite les branches d’échec. Aucun processus extérieur n’est ciblé.
- **Prévention** : après extraction ou renommage d’un helper de processus, rechercher tous ses appelants et vérifier que les nettoyages asynchrones sont attendus avant la sortie du superviseur.
- **Validation** : le premier `pnpm lint` a reproduit les six erreurs; après correction, `pnpm lint`, `pnpm exec eslint tools/dev-local.mjs`, `pnpm typecheck`, `node --check tools/dev-local.mjs`, `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check` et `git diff --check` passent. Aucun test ni démarrage de service n’a été lancé.
- **Limites / risques** : la correction des chemins de nettoyage est vérifiée statiquement; le scénario de panne du service au démarrage et l’arrêt runtime des enfants ne sont pas simulés ici.
