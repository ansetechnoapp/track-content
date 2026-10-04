# Statut de sauvegarde de la sélection média Paroles

- **Contexte** : parcours de sélection d’une vidéo dans `/tools?tool=speech`, le 4 octobre 2026.
- **Symptômes observés** : la sélection média annonçait toujours un succès après un échec HTTP; une erreur retardée d’une sélection antérieure pouvait aussi remplacer l’état d’une requête plus récente.
- **Cause confirmée** : `persistProjectState()` ne renvoyait aucun résultat, et son `catch` écrivait l’erreur sans vérifier si le couple projet/révision était encore courant.
- **Résolution** : la fonction renvoie maintenant un booléen et vérifie le `projectId` ainsi que la révision dans les chemins de réussite et d’échec. `selectMedia()` efface l’ancien message et n’affiche la confirmation qu’après une sauvegarde courante réussie. Une réponse obsolète ne publie ni succès ni erreur tardive.
- **Prévention** : toute action qui annonce le résultat d’une sauvegarde doit recevoir un résultat explicite; les chemins de succès et d’échec doivent tous deux vérifier l’identité et la révision avant de modifier l’interface.
- **Validation** : après les deux corrections, `pnpm typecheck`, ESLint ciblé sur `capcut-speech-studio.tsx` et `git diff --check` passent. Aucun brouillon CapCut réel n’a été modifié et aucun test automatisé n’a été lancé.
- **Note de diagnostic** : une commande PowerShell de tri a échoué parce que le pipeline suivait directement un bloc `foreach`; une recherche `rg` a ensuite échoué sur des guillemets incompatibles avec l’analyse PowerShell. Aucune de ces commandes n’a modifié le dépôt. La recherche a été reprise avec une collection intermédiaire puis un motif littéral entre apostrophes.
- **Limites** : l’interface n’a pas été exercée contre le serveur local; le chemin exact du message à l’écran reste à confirmer pendant une panne CapCut contrôlée.
