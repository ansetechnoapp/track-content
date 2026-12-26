# Nettoyage du disque et purge des anciennes copies du logiciel — 26 décembre 2026

Demandes de l’utilisateur : trouver les fichiers inutiles de `C:\Users\kevin\Allproject`, les envoyer à la corbeille « pour l’instant », puis ajouter une purge automatique des anciennes copies.

## Faits observés

- `Allproject` occupait 215,6 Gio réels (456 046 fichiers).
- `target/agent-updates` contenait 78 copies complètes du logiciel, d’environ 0,5 Go chacune. Deux servaient : celle de `latest.json` et celle du raccourci du menu Démarrer.
- Le reste venait surtout de `target/debug` (sessions incrémentales et objets orphelins) et de 13 caches de compilation annexes (`--target-dir`).
- La corbeille de C: était limitée à 19,7 Go. Au-delà, Windows efface définitivement les éléments les plus anciens, sans avertir.

## Cause

`Build-AgentUpdate.mjs` publiait une copie à chaque build et n’en supprimait aucune. Les caches annexes n’avaient pas de propriétaire.

## Résolution

1. Limite de la corbeille de C: relevée à 200 Go, puis 95 735 fichiers déplacés. L’espace ne revient qu’une fois la corbeille vidée.
2. `packaging/agent-update-retention.mjs` supprime les copies périmées après chaque publication. La règle et ses exceptions sont dans [le guide de pilotage](../../native/track-content-desktop/docs/agent-first/live-control.md).
3. `Build-AgentUpdate.mjs` ne limite plus Cargo à un cœur (`--jobs 1`, choisi le 13 octobre pour passer l’admission mémoire). Il utilise tous les cœurs ou le plafond `TRACK_RESOURCE_CPU_THREADS`, et en réserve un de moins : sinon la galerie B-roll, qui garde un cœur tant qu’elle est ouverte, bloquerait la publication.
4. Option `--diagnostics` retirée du même script et du guide : la fonctionnalité `gui-diagnostics` avait disparu le 10 décembre (commit `6280e730`), donc l’option échouait.

## Prévention

- Chercher les jonctions avant toute suppression récursive : `target/frame-comments-verified` contenait quatre liens vers le cache actif `target/debug`.
- Windows laisse renommer le dossier d’un programme ouvert. Pour savoir s’il tourne, ouvrir son `.exe` en écriture : l’accès est refusé tant qu’il s’exécute.
- Supprimer un cache `--target-dir` annexe à la fin de la tâche qui l’a créé.

## Validation

- Nettoyage : `Allproject` revient à 53,7 Gio; aucun fichier suivi par Git n’a été retiré. `cargo test --workspace --lib --bins --no-run` réussit sans recompiler de paquet.
- Purge : 8 tests passent, cinq fois de suite. Chacune des 13 protections retirées à tour de rôle fait échouer au moins un test.
- Script complet exécuté dans un faux dépôt avec un faux profil Windows et une compilation simulée : 13 situations conformes, dont une copie ouverte pendant la publication, une copie privée du raccourci, la galerie ouverte et un rendu en cours.
- Vraie compilation, sans publication, dépendances en cache : 86 s avec 8 cœurs, 3 paquets, pic mesuré de 2,96 Gio. La réservation passe de 3072 à 4096 Mio pour garder une marge.

## Limites

- `packaging/test-gui-snapshots.mjs` et `tests/agent-runtime-smoke.mjs` visent encore l’ancienne interface egui. Ils sont laissés en place, hors service.
- Une recompilation complète, dépendances comprises, n’a pas été mesurée.
- Aucune vraie publication n’a encore exécuté la purge. Si la prochaine contient du code nouveau, `507fd47f…` partira; `f888fb5b…` restera tant que le raccourci l’ouvre.
- La redirection de Codex est simulée par un fichier; elle n’a pas été provoquée dans l’application réelle.
