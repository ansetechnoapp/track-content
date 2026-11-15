# Revue diagnostique — Visuels du script

Captures du 15 novembre 2026 depuis le build `gui-diagnostics`; les trois manifestes référencent le même binaire (`1bda45de25201f44cfc381980c2e3f49cd0e67172cfa63aa9585aeacb6f85604`). La fixture crée un script, une composition et une illustration PNG locale dans un profil temporaire. Aucun média ou projet utilisateur n’est lu ou modifié.

## Résultat visuel

- La galerie et le ruban Visuels affichent la vignette 16:9 chargée en arrière-plan.
- L’aperçu photo de l’inspecteur est visible à 1920 × 1080, commence dans la zone visible à 1280 × 820 et se trouve sous la ligne de flottaison à 980 × 780, où l’inspecteur se défile.
- Les trois captures ont été examinées; les cartes ne déforment pas l’image et les panneaux restent sans chevauchement.
- Les blocs de script, voix, slots vides et plans ont maintenant des infobulles de début, fin et durée au milliseconde. Le test vérifie le format et le calcul; les captures framebuffer sans survol ne prouvent pas l’apparence de l’infobulle.

## Vérification et limites

Build diagnostique réussi avec 24 avertissements `dead_code`. Les 44 tests `script_visual` passent; le test SQLite `schema_thirteen_adds_agent_import_receipts_and_reopens_idempotently` passe aussi séparément. `visualInspectionComplete` est `true`; `actionParityTested`, `humanApprovalTested` et `releasePackageTested` restent `false`.

Le parcours final sur un projet réel avec recherche Agent, remplacement local et transfert reste à faire quand l’utilisateur indiquera un projet explicitement réservé aux essais.
