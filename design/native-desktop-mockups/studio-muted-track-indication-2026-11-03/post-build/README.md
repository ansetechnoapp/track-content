# Preuve logicielle post-build — 3 novembre 2026

## Build exécuté

Commande lancée depuis le dépôt :

```powershell
node native/track-content-desktop/packaging/Build-AgentUpdate.mjs --diagnostics
```

Le premier essai a échoué parce que `egui::Color32::from_rgba_unmultiplied` n’est pas une fonction `const`. Les deux voiles de couleur ont été déplacés dans des fonctions du thème (`track_hidden_row_tint` et `track_hidden_clip_tint`). La reconstruction s’est terminée avec succès : `Finished dev profile ... target(s) in 8m 06s`.

- Bundle : `feab453267b236bf63c7359e644d8f5766272f67b80dc6f90be12fe02c175197`.
- Exécutable : `target/agent-updates/feab453267b236bf63c7359e644d8f5766272f67b80dc6f90be12fe02c175197/track-content-desktop.exe`.
- SHA-256 exécutable : `22282840805ed5122ce72e4a6611e988b97cbc043e89b638062ea8bdd84626cc`.
- SHA-256 manifeste runtime CEF : `59ae453848b8ce08ab7c3108f4a345cb29b83afbf6cc5840eeb6e7d00546f4ed`.
- Le manifeste lie le bundle, l’exécutable et le runtime; les empreintes ont été relues après construction. Le raccourci Windows n’a pas été activé.

## Preuve dans l’application

Le bundle ci-dessus a été lancé directement. `agent-control status` confirme le processus `21268` à ce chemin, la vue **Montage vidéo**, le projet **Expérience avec une bouteille Mirinda**, la composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, `dirty=false`, `saving=false` et `worker_active=false`.

La capture a été prise avec `node native/track-content-desktop/agent-control.mjs snapshot`. `scope=egui_framebuffer`, session `a99c3fd8-24cf-4ac9-9fee-bd8705e7c83c`, résolution 1920 × 1028, empreinte SHA-256 `8553bbf172a8f8cd3729777c0a5d0a51194455823062875e741986d9364f2263`.

![Capture réelle de la timeline après reconstruction](desktop-timeline-actual.png)

- **Piste 1** est visible : ses vignettes gardent leur couleur normale.
- **Piste 4** montre l’œil barré et ses clips sont nettement atténués en gris.
- Les clips restent présents et lisibles dans leur ligne.

Le fichier complet [`desktop-montage-video-1920x1028.png`](desktop-montage-video-1920x1028.png) conserve le contexte de l’application; son SHA-256 est `8553bbf172a8f8cd3729777c0a5d0a51194455823062875e741986d9364f2263`. Le recadrage affiché ci-dessus mesure 1290 × 390; son SHA-256 est `077fbb90d7d881a867d471ce03f8fb1c190bf0e328ed8ba6a210912749db25d6`.

Cette capture provient du framebuffer egui; le lecteur WebView2 enfant n’y est pas inclus. La timeline visée est une surface native egui. Le dock Terminal est ouvert à droite dans la capture complète, sans recouvrir la timeline.

## Audit

Une relecture indépendante du code n’a pas trouvé de défaut après correction. Le build valide la compilation et la capture réelle confirme l’état masqué face à une piste visible. Aucun test automatisé n’a été lancé; le contour cyan sélectionné et le badge de partage en état actif ne figurent pas dans cette composition et restent à contrôler dans ces états.

La relecture visuelle indépendante n’a trouvé aucun défaut : la piste visible garde ses vignettes en couleur, la piste masquée est nettement grisée, et le surlignage de la piste sélectionnée reste distinct. Les petits libellés restent lisibles dans le recadrage. Le partage n’étant pas actif, son badge n’est évalué que dans le code.
