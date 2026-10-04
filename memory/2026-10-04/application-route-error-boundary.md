# Reprise après erreur de route de l’application

- **Contexte** : audit de robustesse React/Next de l’application web le 4 octobre 2026, dans le cadre de l’amélioration de la gestion des erreurs.
- **Symptôme observé** : `app/studio/error.tsx` fournissait déjà une reprise locale à Studio, mais aucune frontière `app/error.tsx` ne couvrait les erreurs des autres routes de l’application.
- **Cause confirmée** : la récupération était définie uniquement pour le segment Studio; un rendu de route en échec ailleurs n’avait pas d’écran racine expliquant la situation et proposant une reprise.
- **Résolution** : ajout de `app/error.tsx` comme frontière client de route. Elle offre `reset`, un retour vers `/tools`, un résumé exact sur la conservation des données et le digest de l’erreur sans afficher la pile. Le CSS dédié garde le panneau lisible et les actions accessibles au clavier.
- **Prévention** : conserver une frontière au niveau application et des frontières locales aux segments qui ont un parcours de reprise propre. Montrer les erreurs techniques avec un message compréhensible, proposer une action faisable et ne pas promettre de conserver les changements uniquement en mémoire.
- **Validation** : `pnpm exec eslint app/error.tsx` et `pnpm typecheck` terminent sans diagnostic. Aucun test ni parcours graphique n’a été exécuté pour cette tranche.
- **Limites / risques** : cette frontière couvre les erreurs de route sous le layout racine, pas une défaillance du layout lui-même; aucun `global-error.tsx` n’a été ajouté. La vérification visuelle et le comportement réel de `reset` restent à confirmer dans l’application.
