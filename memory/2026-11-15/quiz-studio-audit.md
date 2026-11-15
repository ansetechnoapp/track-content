# Audit et preuves du Studio Quiz — 15 novembre 2026

## Résultat de la reprise

L’intégration Quiz a été corrigée puis vérifiée dans une vraie fenêtre Desktop avec deux compositions d’essai. Le modèle, les commandes, les opérations de timeline et les contrats de layout sont couverts par les contrôles ciblés ci-dessous. Le parcours réel a aussi produit une prévisualisation Pixi de 9 secondes; l’export final pleine définition reste à valider.

## Corrections et portée

- `QuizClip` participe maintenant aux opérations de contenu et de timeline déjà utilisées pour les autres clips, dont le déplacement. Les régressions observées sur le déplacement et la visibilité des clips Quiz dans les vues Timeline ont été corrigées.
- L’Inspecteur s’ouvre sur un clip Quiz sélectionné, expose le modèle, le pays, la question, A/B/C, la bonne réponse, la durée, l’indice CSS, les couleurs, le CTA dédié et la commande d’éclatement. Le panneau Quiz reste dans le panneau gauche.
- La durée est bornée silencieusement entre 5 et 15 secondes. Le drapeau CSS est conservé comme indice par défaut et une image importée peut le remplacer.
- Les compositions acceptent les ratios exacts 9:16 et 16:9. Le paysage utilise un split-screen; les ratios non pris en charge sont rejetés.
- Le runner HyperFrames et le renderer Pixi gardent le calcul temporel déterministe et le nombre d’images adapté aux FPS rationnels. Les tests vérifient les contrats et la géométrie; le parcours Ghana ajoute une inspection d’images réelles du renderer Pixi.
- L’outil `agent-control` peut piloter les gestes souris, clavier et défilement de l’interface. Le CLI `input` déduit le contexte de destination actif avant d’envoyer l’action.

## Vérifications ciblées

- Tests Rust du binaire Desktop filtrés sur Quiz : **19 réussites, 0 échec**. Ils incluent le modèle, le clamp de durée, l’ajout, le déplacement, le drag/drop et l’acceptation/rejet des ratios.
- `node --test tests/quiz-composition-contract.test.mjs` : **3 réussites, 0 échec**. Couvre la préparation 9:16/16:9, le split-screen HyperFrames, le compte d’images à FPS rationnels et la géométrie Pixi sans chevauchement.
- `node --check` réussit pour `composition-renderer.js`, `studio-hyperframes-scene.mjs`, `studio-hyperframes-composition-render.mjs` et `studio-composition-render.mjs`.
- Les sources Rust Quiz ont été formatées avec `rustfmt`; `git diff --check` ne signale pas d’erreur.
- `cargo build --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit. L’application Desktop de l’essai a été ouverte depuis ce build. Un avertissement préexistant signale `append_session_log` inutilisé dans `tools_web_workspace.rs`.
- La suite Rust complète n’a pas été relancée après la prise en charge du paysage. Lors du passage précédent, elle a donné **993 réussites, 4 échecs et 4 tests ignorés** : trois échecs déterministes dans des zones hors Quiz déjà modifiées, et un échec EOF/TCP qui réussissait à la relance isolée. Ces résultats ne sont pas présentés comme une suite verte.
- `editing-studio text-audio preview` a terminé le run Pixi 31ff5d54-a0a7-4138-b267-ea117527323f sur la composition paysage, révision 2. Le rapport `completed` atteste PixiJS 8.19.0/WebGL 2/WebCodecs H.264, 800 × 450, 30 i/s, 270 images et 9 s. L’image de révélation à 8,5 s a été inspectée; A (Ghana) est en vert, les autres options sont atténuées et le CTA est visible. Le rapport, la requête, l’image et le MP4 sont conservés dans le dossier du cas pratique.

## Parcours réel dans Desktop

Le test utilise le profil synthétique isolé C:/Users/kevin/.track-content/worktrees/a54cd902a1e72c36/TrackContent/Desktop, distinct du profil normal. Les fichiers de projet locaux sont sous C:/Users/kevin/AppData/Local/Temp/track-content-quiz-practice-20261115-a54cd902/Projects. Le projet projet-53e2f1a9-0b11-4804-a8b3-719e3f42a6aa est local et sa liaison CapCut reste bloquée/non vérifiée.

1. En portrait, la composition `0b187c76-a387-45db-8afd-a4eefb2da3e7` (1080 × 1920, révision 7) contient le clip Ghana à 8 s, durée 9 s, CTA modifié, puis le clip Sénégal déplacé à 17 s. Le preset Sénégal a été appliqué depuis la galerie.
2. En paysage, la composition `7221cf68-06e8-4beb-936d-0b1c7262fc13` (1920 × 1080, révision 2) contient le clip `73dae9f8-d282-4c74-8482-3fefb64f2f38`, inséré par drag/drop de Scanner national et sauvegardé au premier temps image (66 667 µs). L’inspecteur confirme Ghana, le choix A et 9 s.
3. Le défilement de l’inspecteur a révélé l’indice CSS, les couleurs, le CTA et le bouton d’éclatement. Le statut de session au dernier snapshot indique `dirty: false`, le clip Ghana sélectionné et le processus Desktop actif.

Les captures et les détails reproductibles sont dans [le dossier du cas Ghana](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/README.md), notamment [l’inspecteur 16:9](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/live-quiz-landscape-inspector.png), [l’interface avec le quiz sélectionné](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/live-quiz-landscape-after-render.png), [l’image du rendu à 8,5 s](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/rendu-pixi-paysage-reponse-8-5s.png) et [la prévisualisation MP4](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/rendu-pixi-paysage-quiz-9s.mp4). Le rapport vérifiable et la requête utilisée sont joints dans ce dossier.

## Limites restantes

- Le runtime CEF 154.0.34 était absent du dossier initial du build; une copie locale compatible a été reprise depuis un autre worktree puis vérifiée par l’application. Ce runtime est ignoré par Git et n’est pas un changement de source livrable.
- Le rendu ciblé Pixi est vérifié, mais sa sortie 800 × 450 est une prévisualisation mise à l’échelle, pas un export final 1920 × 1080. La vue historique Aperçu du montage reste noire sans source vidéo; elle est distincte du renderer de composition.
- Le scrubbing interactif et la lecture dans le lecteur de la timeline n’ont pas été testés. L’éclatement en calques est visible dans l’inspecteur, mais son exécution n’a pas été testée. Le rendu HyperFrames n’a pas été exécuté de bout en bout.
- Aucun média d’indice optionnel, contenu de production ou identité CapCut n’a été importé ou modifié.

Le worktree contient de nombreuses modifications préexistantes sans rapport avec Quiz. Elles ont été préservées; aucun nettoyage général ni commit n’a été effectué.
