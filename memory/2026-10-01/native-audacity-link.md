# Liaison Audacity persistée dans Track Content Desktop

## Contexte

Poursuite de la migration native /tools le 1 octobre 2026. Le module Audio avait déjà quatre actions Audacity en lecture seule, mais ne persistait aucune liaison native.

## Symptôme observé

Le registre natif exposait la santé Audacity, l’inventaire .aup3, les pistes et le préflight de liaison. Aucune action ne sauvegardait ensuite le projet et la piste choisis dans Desktop ou dans Opérations et résultats.

## Cause confirmée

Le runner audacity-native-runner.mjs ne reconnaissait que les actions health, projects, info et preflight; le schéma SQLite Desktop n’avait pas de table de liaison Audacity.

## Résolution

- Ajout de audacity.link-status (lecture seule) et audacity.link-save (écriture Desktop confirmée) au registre des scripts et aux raccourcis du module Audio.
- link-save refait le préflight par la passerelle Audacity, relit les pistes avec la même empreinte, valide l’identifiant et le nom exacts de la piste, puis contrôle dans une transaction SQLite que le projet Desktop actif et son brouillon CapCut lié portent exactement le même titre.
- Ajout de la table audacity_links, avec unicité du projectId et du chemin Audacity normalisé. Un remplacement de chemin exige le choix explicite replaceExisting=true et l’empreinte actuelle exacte; une liaison identique est idempotente.
- La liaison et une opération audio sont enregistrées dans la même transaction; la liaison désigne le draftId CapCut au moment de la décision. watcherEnabled reste à false.
- Le runner refuse le lancement direct de link-save sans les identifiants d’approbation Desktop. Le CLI générique refuse l’exécution des scripts en écriture; leur confirmation reste dans l’interface Desktop.
- Correction de l’écran Vectorize du workspace partagé révélée par la compilation : état manquant vectorize_profile/vectorize_prompt, puis emprunt de vectorize_result conservé pendant que la closure modifiait l’application.
- Mise à jour du catalogue, de la matrice et du README natifs.

## Prévention

Toute sauvegarde de liaison Audacity doit refaire un préflight live et une lecture de piste avec l’empreinte courante. Ne jamais écrire une liaison sur la seule base des valeurs de formulaire; vérifier le titre exact, l’unicité du chemin, la révision du projet et le draftId CapCut sous transaction. La surveillance, les variantes et les écritures CapCut restent des fonctions séparées jusqu’à leur adaptation native.

## Validation

- Tests Node ciblés : 35/35 pour le runner, la persistance de liaison, l’unicité, l’idempotence, les commandes fermées, le pipeline Audacity existant et le registre de scripts.
- Tests Rust : 67/67 après rétablissement de la compilation de l’écran Vectorize.
- cargo run -- tool audio expose les six actions enregistrées, dont audacity.link-save; cargo run -- tool captures expose le précontrôle CLI en lecture seule.
- node --check pour le runner Audacity et le registre; git diff --check réussit, avec avertissements de conversion LF/CRLF signalés par Git.
- Les validations utilisent SQLite et des résultats Audacity synthétiques. Aucun projet Audacity réel, brouillon CapCut ni média utilisateur n’a été ouvert ou modifié.

## Limites / risques

La surveillance continue, les traitements de prises, les approbations audio/transcription, le lecteur comparatif et l’écriture dans une nouvelle piste CapCut ne sont pas encore portés dans Desktop. L’action de liaison n’a pas été essayée contre Audacity actif ni dans l’interface sur un projet réel; l’installateur Windows complet reste à livrer. Les identifiants d’approbation transmis au processus enfant empêchent le lancement accidentel depuis les chemins CLI documentés, mais ne constituent pas une frontière de sécurité contre un autre processus du même compte qui pourrait falsifier son environnement.
