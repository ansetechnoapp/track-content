# Audit Rétention, Storyboard & Anti-Slop YPP (`ypp_retention_anti_slop_audit`)

## Objectif & périmètre

Ce skill assure le contrôle qualité de bout en bout entre le **Storyboard (Porte B)**, le **Montage (`drift`)**, le **Visionnage vidéo réel (`vision`)** et la **Livraison YouTube (YPP)** : 0 carte de travail, Hook `0–30 s` dynamique avec 1 point focal clair, `max_static_span_sec` respecté, `blocker_count == 0` en droits d'auteur et `syntheticDisclosureChecked` vérifié.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio storyboard check <id> --for-transfer
track-content-desktop --compact editing-studio storyboard drift <id>
track-content-desktop --compact editing-studio preview capture --project-id <id> --composition-id <id> --contact-sheet 12 --start-sec 0 --end-sec 30
track-content-desktop --compact editing-studio retention audit --project <id> --composition <id>
track-content-desktop --compact editing-studio copyright audit --project <id> --composition <id>
track-content-desktop --compact vision ensure <request.json>
track-content-desktop --compact vision show <mission-id> --section corrections
```

## Procédure étape par étape

1. **Vérifier le contrat Storyboard & les écarts montage** : lancer `editing-studio storyboard check <id> --for-transfer` (0 carte de travail, 0 licence manquante, 0 remarque ouverte bloquante) et `editing-studio storyboard drift <id>`. Corriger tout plan manquant ou décalé involontairement ; ne jamais écraser une retouche humaine volontaire (la mentionner dans le reçu).
2. **Inspecter le Hook 0–30 s** : générer une planche contact ciblée via `editing-studio preview capture --project-id <id> --composition-id <id> --contact-sheet 12 --start-sec 0 --end-sec 30` et vérifier les changements visuels toutes les 2 à 5 secondes.
3. **Exécuter l'audit rétention** : contrôler `max_static_span_sec` et les 3 hotspots anti-diaporama (`SLIDESHOW_HOOK_NO_MOTION`, `CAPTIONS_OCCLUDED_BY_VISUAL`, `VISUAL_GAP_DETECTED`).
4. **Exécuter l'audit copyright & YPP** : vérifier `blocker_count == 0`, licences vérifiées et `syntheticDisclosureChecked`.
5. **Passer la sonde vidéo Vision (si un moteur est disponible)** : appeler `vision ensure <request.json>` puis lire uniquement `vision show <mission-id> --section corrections` afin d'éliminer les défauts invisibles sur JSON seul (fluidité, lisibilité en mouvement, mix SFX audible).
