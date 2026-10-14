# Audit de redimensionnement en direct

Audit du Navigateur avec le vrai panneau natif, le HWND Chromium enfant et un profil CEF jetable. Trois pages HTTP locales ont été restaurées; la deuxième était active. Les captures proviennent du bureau pendant les essais, pas d’une maquette.

## Résultats

| Parcours | Résultat observé |
|---|---|
| Dock droit | Réduction de 800 à 330 points, agrandissement à 720, puis 240 déplacements continus de 400 à 840 points. La géométrie CEF finale et les pixels de la page sont corrects; 0 frame hors panneau. |
| Dock inférieur | Réduction de 600 à 430 points, agrandissement à 620, puis 240 déplacements continus de 500 à 620 points. La géométrie finale et les pixels sont corrects; 0 frame hors panneau. |
| Seuil de présentation | Les cas 330, 559 et 560 points sont couverts par `browser_page_tabs_switch_layout_at_560_points_and_keep_the_viewport_anchored`; la suite native passe. Le rail compact est aussi visible dans la capture à 330 points. |
| Suite native | Binaire de tests déjà compilé : **345 réussis, 0 échec, 1 ignoré**, en 16,09 s. La suite comprend restauration et validation des instantanés, seuil 560, commandes Flow et verrouillage pendant l’import. |

Les mesures pendant le glisser montrent un décalage temporaire maximal d’un pas entre la demande egui et la position du HWND CEF : 11 pixels à droite et 6 pixels en bas. Il ne s’accumule pas; la géométrie se stabilise sur la dernière demande et les captures finales peignent la page attendue.

## Captures

- [Dock droit — rail compact à 330 points](right-330-compact.png)
- [Dock droit — liste et viewport à 720 points](right-720-expanded.png)
- [Dock inférieur — liste et viewport à 620 points](bottom-620-expanded.png)
- [Dock inférieur — fin du parcours continu](bottom-continuous-resize.png)

Les rapports détaillés et captures brutes sont conservés sous [`work/gui-diagnostics/browser-tabs-audit-2026-10-13`](../../../../work/gui-diagnostics/browser-tabs-audit-2026-10-13) : `right-final/report.json`, `bottom/report.json`, et les PNG de chaque parcours.

## Correction du harnais et limites

Le premier essai du dock inférieur à 430 points a atteint la géométrie attendue, mais la fenêtre de diagnostic débordait sous la barre des tâches; le contrôle des pixels ne pouvait donc pas voir le centre du viewport. Le harnais a été corrigé pour choisir une taille initiale fondée sur la zone de travail Windows et attendre que le HWND CEF rejoigne ses bornes après un redimensionnement externe. Ces changements concernent uniquement `gui_diagnostics`.

La recompilation des sources après cette correction n’a pas abouti : les modifications en cours dans `native/track-content-desktop/src/editing_studio/design.rs` contiennent une erreur `FromSql` vers `u64` à la ligne 1450. Ce fichier et les autres changements Editing Studio ont été laissés intacts. Le binaire de tests compilé avant ces changements a été exécuté directement et a réussi; le nouveau code de harnais n’a donc pas encore été vérifié par compilation. Une tentative de reconstruire le runtime CEF a aussi été bloquée par un refus d’accès lors du renommage du cache `cef-dll-sys`; les essais en direct ont utilisé le runtime déjà présent.

Le contrôle des pixels après réduction du dock inférieur à 430 points reste à rejouer avec le harnais recompilé. Les autres états du dock inférieur et son parcours continu ont passé les contrôles géométriques et visuels. Aucun défaut du navigateur produit n’a été mis en évidence dans les parcours réussis.
