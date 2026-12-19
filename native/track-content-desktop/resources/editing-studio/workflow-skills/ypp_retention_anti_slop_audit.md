# Audit Rétention & Anti-Slop YPP (`ypp_retention_anti_slop_audit`)

## Objectif & périmètre

Ce skill assure le contrôle qualité final avant export ou publication YouTube (YPP). Il vérifie la solidité du Hook `0–30 s`, l'absence de plans fixes prolongés (`max_static_span_sec`), la conformité des droits d'auteur (`blocker_count == 0`, licences CC0/vérifiées) et la case `syntheticDisclosureChecked`, en utilisant exclusivement les commandes natives de Track Content (zéro contournement FFmpeg ou Python externe).

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio preview capture --project <id> --composition <id> --contact-sheet
track-content-desktop --compact editing-studio retention audit --project <id> --composition <id>
track-content-desktop --compact editing-studio copyright audit --project <id> --composition <id>
```

## Procédure étape par étape

1. **Inspecter le Hook 0–30 s** : générer une planche contact via `editing-studio preview capture --contact-sheet` et vérifier que les 30 premières secondes enchaînent des changements visuels clairs toutes les 2 à 5 secondes.
2. **Exécuter l'audit rétention** : lancer `editing-studio retention audit` pour contrôler le seuil dynamique `max_static_span_sec` et détecter toute plage statique ou chute d'énergie.
3. **Exécuter l'audit copyright & YPP** : lancer `editing-studio copyright audit` et vérifier que `blocker_count == 0`, que chaque média possède une licence CC0 ou vérifiée et que `syntheticDisclosureChecked` est renseigné si du contenu IA est présent.
4. **Corriger avant livraison** : si un bloqueur apparaît, remplacer le média ou découper la plage statique directement dans la composition avant de relancer l'audit.

## Pièges à éviter & critères de vérification

- **Zéro contournement externe** : ne jamais bricoler un export ou une vérification via FFmpeg/Python hors du Studio.
- **Ne pas ignorer un warning de licence** : toute source non vérifiée doit être remplacée ou documentée.
- **Critère de validation** : `retention audit` conforme et `copyright audit` avec `blocker_count == 0`.
