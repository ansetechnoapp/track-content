# Écoute intégrée des sorties du pipeline Audacity — 1 octobre 2026

## Contexte

Track Content Desktop 0.1.0; raccord de la préécoute audio du panneau Opérations au workspace natif Audacity.

## Symptôme observé

Les fichiers de run Audacity pouvaient être ouverts dans l’application Windows associée ou copiés, mais pas écoutés depuis le workspace Desktop.

## Cause confirmée

Le lecteur audio MCI/FFmpeg existait seulement dans Opérations et résultats. Le panneau Audacity ne proposait que l’ouverture externe pour ses fichiers audio.

## Résolution

Les sorties dont le type MIME est audio présentent maintenant « Écouter dans Desktop ». L’action réutilise le lecteur natif, valide l’empreinte SHA-256 enregistrée, passe par le résolveur de stockage Desktop et prépare un WAV temporaire avec FFmpeg. Le panneau affiche lecture, pause/reprise, arrêt et position pendant que l’action `audacity.run-files` est sélectionnée; quitter cette action ferme le lecteur et retire le WAV temporaire.

## Prévention

Ne pas lancer le lecteur avec un chemin libre. Garder le contrôle du stockage Desktop, de l’empreinte, des limites audio et du cycle de nettoyage. Un seul lecteur MCI est actif à la fois.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 90 réussis, 0 échec, 1 ignoré après le raccord.
- `git diff --check` sur l’application et sa documentation : réussi.
- Le test ciblé `imports_real_project_production_to_a_temporary_desktop_copy_when_configured`, avec `TRACK_CONTENT_TEST_PROJECT_SOURCE=project`, a réussi : 1/1 en 283,17 s, 90 tests filtrés. Il valide les 7 projets, plus de 2 Gio de livrables, les exécutions historiques comptées et le rejeu idempotent de l’import sur copie temporaire.
- `Build-DesktopPackage.ps1` a inclus ces sources dans un nouvel assemblage Release. Le ZIP a passé 7-Zip (47 581 fichiers) et `test-runtime-package.ps1` a terminé avec code 0 dans un profil temporaire.

## Limites

L’écoute séquentielle est intégrée; une comparaison simultanée A/B n’existe pas. Le nouveau paquet installé a passé le smoke test, mais le son MCI réel et l’affichage visuel Release restent non vérifiés. Les modules restent partiels et `/tools` demeure actif.
