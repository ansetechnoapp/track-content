# Studio de montage et HyperFrames Studio — position initiale du panneau

## Maquettes ciblées pré-code

Les deux images sont des détails de la barre native issus des captures diagnostiques du code courant. Elles illustrent le seul changement demandé : panneau partagé à droite sélectionné, ancrage inférieur désactivé.

- [Studio de montage — état proposé](proposed-editing-toolbar.png)
- [HyperFrames Studio — état proposé](proposed-hyperframes-toolbar.png)
- [Spécification des contrôles](implementation-spec.md)
- [Studio de montage avant modification](baseline-pre-change/editing-studio.png)
- [HyperFrames Studio avant modification](baseline-pre-change/hyperframes-studio.png)
- [Studio de montage après build](post-build-1920x1080/editing-studio.png)
- [HyperFrames Studio après build](post-build-1920x1080/hyperframes-studio.png)
- [Manifeste des captures](post-build-1920x1080/snapshots.json)

La capture utilisateur jointe montre l’état précédent du Studio de montage, avec une interface centrale de revue. Dans le checkout courant, la capture de diagnostic `editing-studio-home-panel.png` montre une interface différente (« Éditeur proposé »). Les deux confirment la même barre supérieure et les icônes visées, mais ne sont pas considérées comme le même build. Les maquettes se limitent donc volontairement à la barre. La capture HyperFrames vérifie son en-tête natif; son framebuffer ne contient pas les pixels du contrôle WebView2 enfant.

## Build et revue visuelle — 13 octobre 2026

La build diagnostique post-changement sélectionne le dock droit dans les deux vues. Les captures montrent le bouton droit en état sélectionné lorsque le panneau est visible, le bouton inférieur désactivé, puis le panneau partagé à droite. La capture Studio montre encore l’état « Éditeur proposé » du checkout courant; la WebView HyperFrames reste blanche dans le framebuffer parce que sa fenêtre enfant n’est pas incluse. La géométrie native est vérifiée à 1920 × 1080; le rendu de la page Web et les interactions par clic dans une fenêtre réelle n’ont pas été observés.

Le manifeste consigne que la préférence enregistrée était `bottom` tandis que l’ancrage effectif est `right`, ce qui confirme que la surcharge propre aux deux studios ne modifie pas la préférence générale.

L’audit ciblé exécute 11 tests avec le filtre `studio` et le test de préférence hors studio séparément : 12 passages, aucun échec. Il couvre le dock effectif, l’état actif des icônes, le clic sur le dock droit, l’ignorance du dock inférieur et la conservation du dock préféré dans les autres vues. `rustfmt --check` et `git diff --check` passent. Le build de développement standard, sans `gui-diagnostics`, a été réactivé après cet audit : SHA-256 `40cb708b7bb1cd7e2eb60ae8458dea35084a74c4763007b6d665f31c6c80a820`. Il signale trois avertissements `unused variable` préexistants dans `src/terminal.rs`.
