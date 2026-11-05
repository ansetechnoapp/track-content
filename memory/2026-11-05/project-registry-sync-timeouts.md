# Timeouts intermittents de synchronisation du registre Desktop — 5 novembre 2026

## Contexte

La vue Projets de Track Content Desktop affiche le registre canonique et signale une synchronisation suspendue avec Studio/D1 et CapCut. L’audit `pnpm run project:registry-audit` est la commande de contrôle prévue par le dépôt.

## Symptôme observé

- Le run `agent-run-74358941-04ee-4fed-8049-999845922798` (`project.registry-sync`, 5 novembre, 12:51:50–12:53:31Z) a expiré sur la sonde Session Tools/D1 et l’inventaire CapCut. Studio/D1 n’a ensuite pas été interrogé.
- Le statut Desktop gardait les projets locaux visibles, mais signalait leurs correspondances comme non vérifiées.
- Une tentative de supervision suivante a dépassé la sonde locale `/tools` après 2,5 s, puis l’attachement après 2 min 05. Le run suivant a confirmé la session `/tools` déjà active sur `127.0.0.1:3100`.
- Le journal du service CapCut contient plusieurs réponses 500 à `/api/capcut/control/projects` avec `ERR_INVALID_STATE: Destination WritableStream is closed`. Il n’a pas d’horodatage par ligne, donc ces erreurs ne peuvent pas être rattachées à un run précis.

## Cause confirmée

- Les échecs enregistrés sont des expirations de délai et d’attachement de services locaux. Leur cause exacte n’est pas établie.
- Le superviseur limitait une sonde `/api/desktop/session` à 2,5 s, alors que des réponses de cette route ont été observées entre 4 et 5,8 s. C’est un défaut confirmé de tolérance au démarrage, mais les journaux ne prouvent pas qu’il explique le timeout du run `74358941`.
- Le diagnostic CapCut était trop large dans `tools/project-registry-audit.mjs` : si le health check réussissait et l’inventaire échouait pour quelque raison que ce soit, le script ajoutait « réponse ne correspondant pas aux racines » sans avoir reçu ni validé les chemins. Le timeout ne prouvait donc pas un écart de racines.
- Les logs `ERR_INVALID_STATE: Destination WritableStream is closed` ne sont pas corrélés à un run. Ils indiquent une réponse fermée lors de l’écriture; ils ne suffisent pas à identifier qui l’a fermée ni pourquoi.
- Un run antérieur du 5 novembre, `agent-run-4b9fedc4-8b10-4694-b520-c7c1e3e1285b`, indique que la projection Desktop avait été appliquée avec reçu validé avant l’échec de l’audit post-écriture.

## Résolution

- Les reprises `agent-run-1c628a4f-5986-4745-a24a-571a2d9b13c2` et `agent-run-8360db51-e29f-4272-b145-438d4ffd551a` ont réussi. Elles rapportent 14 projets (13 actifs, 1 archivé), `in_sync`, aucun finding et aucune ligne SQLite insérée ou mise à jour. La seconde reprise est idempotente.
- La sonde de démarrage `/api/desktop/session` accepte désormais jusqu’à 10 s par essai, sans dépasser la fenêtre totale de reprise de 2 min 05.
- Les appels API de l’audit ont désormais un délai de 12 s et une seconde tentative pour les timeouts, erreurs réseau transitoires et réponses HTTP 5xx. Le rapport conserve le type de panne; le libellé de divergence CapCut n’est produit qu’après réception d’un inventaire valide contenant un chemin effectivement hors des racines gérées.
- Le gestionnaire HTTP ne traite plus comme une erreur serveur une écriture échouée vers une requête annulée ou une réponse déjà fermée.
- Le script de synchronisation ne préfixe plus lui-même son erreur par « Synchronisation suspendue »; l’interface Desktop ajoute ce statut une seule fois, ce qui corrige la répétition visible dans la capture.
- Le projet archivé `00000004` reste `archived_unavailable` parce que son brouillon CapCut est absent et que le remplacement en attente est documenté; cet état est inclus dans le reçu réussi.
- Aucune identité canonique ni donnée D1/CapCut/Desktop n’a été modifiée pendant cette correction; la projection Desktop reste celle relue par les audits.

## Prévention

- Conserver la suspension de toute projection quand une source requise est indisponible.
- Séparer dans le rapport les timeouts, les réponses incompatibles avec le schéma et les chemins réellement hors racines, afin qu’un timeout ne soit jamais décrit comme une divergence de racines.

## Validation

- `pnpm exec node --test tests/agent-script-manager-contract.test.mjs tests/project-registry-audit-api.test.mjs tests/dev-local-session-probe-policy.test.mjs tests/http-response-lifecycle.test.mjs` : 25 tests réussis.
- `pnpm exec node --check` sur les sept scripts/modules modifiés : code 0.
- `pnpm run project:registry-audit` : code 0, état synchronisé; 15 dossiers et lignes d’index, 15 identités Desktop et Studio/D1 (14 actives, 1 archivée), 14 brouillons référencés sur 35 présents dans l’inventaire CapCut.
- Les reçus des deux reprises automatiques montrent `rows_inserted=0`, `rows_updated=0`, `idempotent_replay=true` et `audit_status_after=in_sync`.

## Limites / risques

Les délais plus longs, la reprise bornée et la classification correcte réduisent les faux échecs liés aux lenteurs transitoires; ils ne peuvent pas empêcher une panne réelle, une indisponibilité prolongée ou un service local bloqué. La cause exacte des timeouts d’origine et la cause des réponses fermées restent inconnues.
