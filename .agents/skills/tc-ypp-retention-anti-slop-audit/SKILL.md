---
name: tc-ypp-retention-anti-slop-audit
description: "Audite le Hook 0–30 s, le rythme anti-image fixe, les droits d'auteur et la conformité YPP avant livraison. Utiliser quand : Avant tout export final ou publication YouTube pour valider la rétention, les licences médias et la divulgation synthétique."
metadata:
source: track-content-desktop
section: workflow_delivery
skill_id: ypp_retention_anti_slop_audit
entry_command: "editing-studio retention audit"
---

# Audit Rétention & Anti-Slop YPP

## Intention

Garantir zéro rejet YPP/copyright et une rétention soutenue dès les 30 premières secondes sans contournement externe.

## Quand l'utiliser

Avant tout export final ou publication YouTube pour valider la rétention, les licences médias et la divulgation synthétique.

## Quand ne pas l'utiliser

Ne pas utiliser pour éditer des coupes ou transitions (utiliser jump_cut_silence ou webgl2_transitions_luts_grade).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio retention audit
track-content-desktop --compact editing-studio skills show workflow_delivery ypp_retention_anti_slop_audit
```

## Consigne agent

Exécuter la capture ciblée du Hook 0–30 s (editing-studio preview capture --project-id <id> --composition-id <id> --contact-sheet 12 --start-sec 0 --end-sec 30), l'audit rétention en vérifiant l'absence des 3 hotspots anti-diaporama (SLIDESHOW_HOOK_NO_MOTION, CAPTIONS_OCCLUDED_BY_VISUAL, VISUAL_GAP_DETECTED) et de dépassement max_static_span_sec, puis l'audit copyright (blocker_count == 0) avant livraison.

## Procédure détaillée

# Audit Rétention & Anti-Slop YPP (`ypp_retention_anti_slop_audit`)

## Objectif & périmètre

Ce skill assure le contrôle qualité final avant export ou publication YouTube (YPP). Il vérifie la solidité du Hook `0–30 s`, l'absence de plans fixes prolongés (`max_static_span_sec`), la conformité des droits d'auteur (`blocker_count == 0`, licences CC0/vérifiées) et la case `syntheticDisclosureChecked`, en utilisant exclusivement les commandes natives de Track Content (zéro contournement FFmpeg ou Python externe).

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio preview capture --project-id <id> --composition-id <id> --contact-sheet 12 --start-sec 0 --end-sec 30
track-content-desktop --compact editing-studio retention audit --project <id> --composition <id>
track-content-desktop --compact editing-studio copyright audit --project <id> --composition <id>
```

## Procédure étape par étape

1. **Inspecter le Hook 0–30 s** : générer une planche contact ciblée via `editing-studio preview capture --project-id <id> --composition-id <id> --contact-sheet 12 --start-sec 0 --end-sec 30` et vérifier que les 30 premières secondes enchaînent des changements visuels clairs toutes les 2 à 5 secondes.
2. **Exécuter l'audit rétention** : lancer `editing-studio retention audit` pour contrôler le seuil dynamique `max_static_span_sec` ainsi que les **3 hotspots anti-diaporama** :
   - **`SLIDESHOW_HOOK_NO_MOTION`** : zéro diaporama PNG pur sur le Hook (au moins une vraie vidéo 30 fps ou animation `code_motion`/`vector_rig`/action de scène).
   - **`CAPTIONS_OCCLUDED_BY_VISUAL`** : la piste `Légendes Auto` doit être placée en index `0` de `comp.tracks` (au-dessus de tous les visuels opaques).
   - **`VISUAL_GAP_DETECTED`** : zéro trou visuel `>= 0,5 s` pendant la narration du Hook.
3. **Exécuter l'audit copyright & YPP** : lancer `editing-studio copyright audit` et vérifier que `blocker_count == 0`, que chaque média possède une licence CC0 ou vérifiée et que `syntheticDisclosureChecked` est renseigné si du contenu IA est présent.
4. **Corriger avant livraison** : si un bloqueur ou l'un des 3 hotspots anti-diaporama apparaît, remplacer le diaporama par un rendu 30 fps, remonter `Légendes Auto` en index `0` ou combler le trou visuel directement dans la composition avant de relancer l'audit.

## Pièges à éviter & critères de vérification

- **Zéro contournement externe** : ne jamais bricoler un export ou une vérification via FFmpeg/Python hors du Studio.
- **Ne pas ignorer un warning de licence** : toute source non vérifiée doit être remplacée ou documentée.
- **Critère de validation** : `retention audit` conforme (0 `SLIDESHOW_HOOK_NO_MOTION`, 0 `CAPTIONS_OCCLUDED_BY_VISUAL`, 0 `VISUAL_GAP_DETECTED`) et `copyright audit` avec `blocker_count == 0`.
