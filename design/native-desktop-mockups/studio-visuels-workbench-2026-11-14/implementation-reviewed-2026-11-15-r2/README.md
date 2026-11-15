# Revue diagnostique — Visuels du script

Captures prises le 15 novembre 2026 depuis `target/debug/track-content-desktop.exe`, compilé avec la feature `gui-diagnostics`. Les trois manifestes identifient la même empreinte SHA-256 du binaire et une fixture synthétique sans script, média ni composition utilisateur.

## Résultat visuel

- La timeline affiche deux rubans distincts : Script / Voix et Visuels.
- Les cartes suivent le ratio de la composition cible et gardent les miniatures sans déformation.
- À 980 × 780, les filtres passent sur une deuxième ligne et l’inspecteur défile sans chevauchement.
- Le toast global « Actualisation… » reste visible en bas à droite pendant ces captures.

## Limites de validation

Les captures vérifient le framebuffer natif et l’état de la fixture. Les manifestes conservent `actionParityTested: false`, `humanApprovalTested: false` et `releasePackageTested: false`. Elles ne démontrent pas les gestes réels, les approbations ni un paquet de diffusion. La fixture garde sa révision initiale et ne crée aucun plan Agent ou décision humaine.

La suite ciblée `script_visual` a réussi avec 43 tests; le build diagnostique a réussi avec 24 avertissements `dead_code` portant surtout sur d’anciens helpers non utilisés.
