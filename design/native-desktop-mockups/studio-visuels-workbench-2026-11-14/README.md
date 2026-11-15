# Maquette du workbench Visuels

Référence d’implémentation pour la refonte native de **Studio de montage → Visuels**.

## Captures actuelles

Fixtures `script-visuals`, générées le 14 novembre 2026 avec le build local `gui-diagnostics` et un profil temporaire propre au worktree :

- 1280 × 820 : [PNG](baseline-current-clean-1280-820/editing-studio-script-visuals.png) · [manifeste](baseline-current-clean-1280-820/snapshots.json)
- 980 × 780 : [PNG](baseline-current-clean-980-780/editing-studio-script-visuals-compact.png) · [manifeste](baseline-current-clean-980-780/snapshots.json)

Les manifestes confirment que la révision de fixture reste inchangée. Aucun script, média ou montage utilisateur n’a été utilisé. Le renderer des captures a été ajusté pour le profil isolé par worktree; le nettoyage des navigateurs filtre leurs processus et ne ferme que ceux dont la ligne de commande contient le dossier temporaire de capture.

## Maquettes déterministes

- [Workbench 1280 × 820](mockup-current-1280-820.png)
- [Workbench compact 980 × 780](mockup-current-980-780.png)

Regénération depuis la racine du dépôt :

```powershell
python design/native-desktop-mockups/studio-visuels-workbench-2026-11-14/render_workbench_mockup.py `
  --baseline design/native-desktop-mockups/studio-visuels-workbench-2026-11-14/baseline-current-clean-1280-820/editing-studio-script-visuals.png `
  --output design/native-desktop-mockups/studio-visuels-workbench-2026-11-14/mockup-current-1280-820.png
```

Le même renderer accepte la capture compacte. Le dessin est volontairement synthétique et sert à fixer la structure; il ne fait pas passer les illustrations d’exemple pour des médias réels.

## Handoff UI

- Garder la barre native et l’identité de projet; exposer le nom de vue **Visuels**.
- Remplacer les trois panneaux actuels par la galerie, l’inspecteur narratif et la timeline dédiée décrits dans [la spécification](implementation-specification.md).
- À 1280 px, montrer trois colonnes de cartes; à 980 px, deux. Garder les contrôles essentiels visibles et accessibles au clavier.
- Ne pas écrire dans la composition avant le transfert explicite d’un placement approuvé; conserver les gardes de sauvegarde, changement de projet et récupération.
- Les cartes d’aperçu des maquettes sont vectorielles et factices. L’implémentation doit utiliser les médias et vignettes effectivement validés.

## Audit et captures corrigées — 15 novembre 2026

Captures de la fixture synthétique `script-visuals`, produites avec le build `gui-diagnostics` après correction du débordement des commandes Zoom :

- 1920 × 1080 : [PNG r7](implementation-reviewed-2026-11-15-r7/1920x1080/editing-studio-script-visuals.png) · [manifeste](implementation-reviewed-2026-11-15-r7/1920x1080/snapshots.json)
- 1280 × 820 : [PNG r7](implementation-reviewed-2026-11-15-r7/1280x820/editing-studio-script-visuals.png) · [manifeste](implementation-reviewed-2026-11-15-r7/1280x820/snapshots.json)
- 980 × 780 : [PNG r7](implementation-reviewed-2026-11-15-r7/980x780/editing-studio-script-visuals-compact.png) · [manifeste](implementation-reviewed-2026-11-15-r7/980x780/snapshots.json)

Les trois PNG ont été inspectés après build : le libellé **Zoom**, le curseur, le pourcentage, les boutons −/+, et **Tout voir** restent entièrement dans le cadre, sans chevauchement. La capture à 980 × 780 montre l’aperçu de l’inspecteur sous la ligne de flottaison dans son panneau défilant. La fixture contient une proposition visuelle synthétique; elle vérifie le rendu de la carte et des deux rubans, mais pas le remplissage d’une grille avec plusieurs cartes.

Les trois manifestes attestent le même binaire `gui-diagnostics` (SHA-256 `e40e0190169c51ae84d0ad5ee8e2f508d51dfd88e7bbd95c09227679a7fde03c`), une révision de fixture inchangée et l’absence de plan Agent ou de décision humaine. La suite Rust complète a passé **1 039 tests**, avec **0 échec** et **4 tests ignorés**; les 46 tests `script_visual` et les 3 tests de métadonnées média avaient aussi passé séparément. La dernière correction du groupe Zoom est une modification de disposition : elle a été recompilée et vérifiée visuellement sur les trois tailles. `rustfmt --check`, le parse du schéma JSON et `git diff --check` passent.

`actionParityTested`, `humanApprovalTested` et `releasePackageTested` restent à `false` : aucun parcours interactif d’approbation/remplacement/transfert dans une fenêtre réelle ni paquet de livraison n’a été exécuté. La recette finale 8.4 attend un projet explicitement désigné pour les essais. Le dossier r6 est conservé comme preuve de l’inspection qui a détecté le clipping persistant; r7 contient les captures après correction.

