# Contrat du catalogue des identifiants d’artefact natifs

## Faits observés

Le service d’artefacts et le catalogue Rust contiennent les 18 modules attendus, mais `tests/tool-artifact-catalog.test.mjs` échouait en comparant les 18 IDs du service à un ensemble vide.

## Cause confirmée

Le test cherchait uniquement une invocation Rust compacte `module!("id"`. Les appels du catalogue sont formatés sur plusieurs lignes (`module!(` puis le littéral de l’ID), donc la regex ne détectait aucune entrée. Ce n’était pas un défaut de persistance des artefacts ni un module manquant.

## Résolution et prévention

La regex accepte maintenant les espaces et retours ligne entre `module!(` et le littéral. Une assertion exige exactement 18 appels avant de comparer l’ensemble des IDs; un futur changement de format ou de cardinalité provoquera un échec explicite.

## Validation

`pnpm exec node --test tests/agent-script-manager-contract.test.mjs tests/tool-artifact-catalog.test.mjs tests/capcut-compilation-native-runner.test.mjs tests/capcut-caption-native-runner.test.mjs` passe : 23 tests réussis, 0 échec. Aucun brouillon CapCut utilisateur n’a été utilisé.
