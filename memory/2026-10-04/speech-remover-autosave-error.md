# Échec silencieux de l’enregistrement des décisions SpeechRemover

## Contexte

Le 4 octobre 2026, revue qualité de l’interface d’analyse locale des paroles `SpeechRemover` dans Track Content.

## Symptôme observé

La revue statique a trouvé une sauvegarde différée qui ignorait les rejets de `fetch` et ne vérifiait pas `response.ok`. En cas de coupure réseau ou de réponse HTTP négative, l’interface ne signalait donc pas que les décisions les plus récentes n’étaient pas confirmées comme enregistrées. Aucun échec utilisateur réel n’a été reproduit pendant cette revue.

## Cause confirmée

L’effet React appelait `POST /api/speech/projects/:projectId/state`, puis terminait par `.catch(() => undefined)`. Il ne lisait pas le corps d’erreur et ne traitait pas les statuts HTTP non réussis. La route peut aussi répondre avec succès tout en retournant un `stateRevision` supérieur si une écriture concurrente a déjà gagné; ne vérifier que le statut HTTP aurait donc encore pu afficher un faux succès.

## Résolution

`app/components/speech-remover.tsx` suit maintenant les états d’attente, de sauvegarde, de succès et d’échec. Il vérifie `response.ok` et que la `stateRevision` retournée correspond à celle envoyée, conserve le message renvoyé par le service, borne la requête à 12 secondes et offre un bouton de reprise. Une révision concurrente est signalée et la reprise part de la révision reçue. Un état rattaché au `projectId` courant et l’annulation logique des réponses obsolètes empêchent une réponse tardive de changer l’indicateur d’un autre projet; le nettoyage de l’effet annule aussi le `fetch` encore en cours quand les données changent ou que le composant se démonte. L’affichage est isolé dans `SpeechProjectSaveNotice`; `app/globals.css` donne un style distinct à l’erreur et garde le bouton accessible sur petit écran.

La première passe ESLint a rejeté le changement d’état synchrone dans l’effet React. Le statut « en attente » a été déplacé dans un callback différé; la passe ciblée suivante a réussi.

## Prévention

Pour une sauvegarde asynchrone, ne pas assimiler l’absence d’exception ou un statut HTTP positif à un succès. Contrôler l’accusé de révision, borner l’attente, afficher si l’écriture est confirmée ou incertaine, et fournir une reprise explicite. Lier le résultat au projet/révision de la requête pour qu’une réponse tardive ne remplace pas le contexte actif.

## Validation

- `pnpm exec eslint app/components/speech-remover.tsx` : réussi après correction du premier signalement.
- `pnpm run typecheck` : réussi après le contrôle de révision.
- `git diff --check` : réussi après les dernières modifications.
- Après ajout de l’annulation des requêtes en cours : ESLint ciblé, `pnpm run typecheck` et `git diff --check -- app/components/speech-remover.tsx` réussissent.
- Aucun test automatisé, appel au service local avec panne injectée ni essai visuel de la page n’a été exécuté.

## Limites / risques

Le parcours réel de panne, le conflit de révision et la présentation visuelle restent à vérifier. Un dépassement du délai signifie que l’accusé n’a pas été reçu; le service peut avoir commencé ou terminé l’écriture avant l’annulation du client. Une reprise après révision concurrente est une action explicite qui enregistre ensuite les modifications affichées comme nouvelle révision.
