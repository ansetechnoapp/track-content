# Append CapCut Comparaison depuis Desktop

## Faits observés

Le module Comparaison natif savait sauvegarder un plan et exporter son manifeste, mais il ne pouvait pas ajouter sa comparaison dans le projet CapCut lié. Le service web existant crée un draft distinct et remplace sa timeline; ce contrat n’est pas compatible avec la règle d’append dans le brouillon courant. Le catalogue Desktop indique désormais deux commandes allowlistées : `capcut.comparison-append-preflight` et `capcut.comparison-append`.

## Cause confirmée

Il manquait un runner Desktop qui prouve la liaison `projectId`/`draftId`, contrôle le manifeste émis par Desktop et les actifs CapCut, puis applique une mutation transactionnelle limitée aux pistes ajoutées. Réutiliser le service web aurait créé un autre projet ou écrasé la timeline, et son import de médias n’est pas autorisé par le flux projet.

## Résolution appliquée

- `tools/capcut-comparison-native-runner.mjs` n’accepte que des demandes fermées, vérifie la liaison et le titre exacts dans SQLite, l’artefact Comparison et son SHA-256, la révision, ainsi que le chemin de manifeste dans le dossier du projet Desktop.
- Le préflight exige CapCut fermé et détectable, les deux sources déjà présentes dans le draft lié, un canevas vertical, des miroirs identiques et un scheduler sain. Il ne modifie rien.
- L’append réutilise seulement les matériaux vidéo déjà présents, ajoute les nouvelles pistes à la fin, conserve les pistes et médias existants et met à jour les miroirs avec sauvegarde/restauration transactionnelle. Aucun média externe n’est copié. Une piste A/B absente ou ambiguë bloque l’action.
- Le registre script, `package.json`, le catalogue Rust, la GUI et les documents exposent l’action avec verrou `capcut-write` et approbation Desktop.

## Prévention à conserver

Ne jamais appeler le service web de comparaison pour contourner ce contrat. Vérifier l’identité exacte et la révision du manifeste juste avant l’écriture. Ne pas importer automatiquement une source externe; demander que les ressources requises existent déjà dans le draft lié. N’écrire ni sur un brouillon réel ni sur des miroirs divergents lors des tests.

## Validation

- `pnpm exec node --test tests/capcut-comparison-append-integration.test.mjs tests/capcut-comparison-service.test.mjs tests/agent-script-manager-contract.test.mjs` : 19 réussis, 0 échec; le test d’intégration vérifie aussi le rejet d’un manifeste dont le SHA-256 ne correspond plus au reçu SQLite.
- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 115 réussis, 0 échec, 1 ignoré.
- Smoke du paquet r19 : le test utilise le runner et le service de transaction depuis l’installation temporaire, puis ajoute les pistes dans une fixture synthétique. Pistes/matériaux existants préservés, timeline append-only, miroirs identiques, zéro import. Le test d’installation r19 et 7-Zip passent.
- Aucun projet CapCut utilisateur n’a été utilisé. L’interface n’a pas été inspectée visuellement; un essai sur une copie réelle reste à faire.
