# Annulation active et nettoyage HyperFrames

## Faits observés

Le test installé r31 valide un vrai MP4/WebM et une tentative annulée par un marqueur préexistant. Un test renforcé attend une phase de capture ou d’encodage avant de demander l’annulation : le moteur s’arrête, mais un dossier `.UUID.hf-transaction-XXXXXX` reste dans les sorties. Le contrôle strict du dossier échoue; il n’a pas été assoupli pour ignorer cette fuite.

## Causes confirmées

Le bundle HyperFrames 0.8.41 crée une transaction à côté du fichier destination et la nettoie normalement lors de sa fermeture. Un arrêt forcé interrompt ce nettoyage. Le runner Desktop supprimait seulement les trois fichiers finaux. Son délai maximal arrêtait aussi uniquement le parent, et ses erreurs masquaient les diagnostics du moteur.

## Résolution appliquée

- Le runner arrête l’arbre Windows et attend la fermeture avant de rendre le contrôle et libérer le bail, pour délai, annulation et échec d’inscription.
- Les erreurs incluent les 4 096 derniers caractères de diagnostic.
- Le nettoyage vérifie le dossier canonique sous Desktop et l’UUID, supprime les trois sorties de ce seul job et ses transactions au format exact connu. Une jonction, un lien ou un chemin résolu hors du dossier est refusé. Les sorties d’autres jobs sont conservées. Un échec de nettoyage devient explicite dans l’erreur et la progression.
- Le test de rendu installé attend désormais un moteur actif avant d’annuler et contrôle aussi le statut persistant `cancelled`.
- Le packager inclut les tests requis par son smoke et leurs empreintes, pour que ce contrôle puisse être lancé depuis la distribution sans les tests du dépôt.

## Prévention

Tester l’interruption pendant le travail, pas seulement avant son début. Contrôler toutes les entrées du dossier après annulation. Ne jamais retirer un dossier temporaire par glob global; vérifier son identité, son parent et son absence de lien avant la suppression récursive.

## Validation

Les treize tests HyperFrames/baux/lifecycle passent : options fermées, préflight, budget réel, descendants, délai, annulation active synthétique, diagnostic borné, transactions d’un seul job et refus d’une jonction avec cible intacte. La suite Rust passe 118/0/1; ESLint ciblé passe. Les deux problèmes d’encodage Windows PowerShell du smoke sont également corrigés (BOM, sortie UTF-8 et lecture des journaux UTF-8).

Le ZIP r32 est assemblé par le script officiel, vérifié par 7-Zip et installé depuis son extraction dans un profil temporaire. Son smoke embarqué passe avec code 0 : vrai MP4/WebM, trois artefacts vérifiés, annulation pendant un moteur actif, statut `cancelled`, dossier de sorties revenu à l’état précédent et sorties achevées conservées. Aucun accès `fetch` n’est constaté par la garde. Les anciens fichiers de fixture du test échoué sont conservés uniquement pour diagnostic. Aucun brouillon CapCut utilisateur n’est utilisé.
