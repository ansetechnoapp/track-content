# Preuve du cas pratique Quiz Ghana — 15 novembre 2026

Ce dossier rassemble les captures d’une vraie session de l’application native et la sortie produite par le renderer de composition Pixi. Les captures live proviennent du framebuffer egui; la capture de rendu et la vidéo viennent de la prévisualisation ciblée du moteur.

## Cas joué dans l’interface

- Profil Desktop actif de démonstration : C:\Users\kevin\.track-content\worktrees\a54cd902a1e72c36\TrackContent\Desktop. C’est un profil synthétique isolé, distinct du profil normal.
- Dossier de projet local : C:\Users\kevin\AppData\Local\Temp\track-content-quiz-practice-20261115-a54cd902\Projects.
- Projet de pratique : projet-53e2f1a9-0b11-4804-a8b3-719e3f42a6aa (« Cas pratique Quiz Ghana »), local, liaison CapCut bloquée et statut non vérifié.
- Composition portrait : 0b187c76-a387-45db-8afd-a4eefb2da3e7, 1080 × 1920, révision 7. Le quiz Ghana commence à 8 s et dure 9 s; son CTA a été modifié. Le quiz Sénégal commence à 17 s.
- Composition paysage : 7221cf68-06e8-4beb-936d-0b1c7262fc13, 1920 × 1080, révision 2. Le clip Ghana 73dae9f8-d282-4c74-8482-3fefb64f2f38 a été déposé depuis la galerie à 66 667 µs, avec A = Ghana, et dure 9 s.
- Dans l’interface, le drag/drop, le changement de preset, le CTA, le déplacement du quiz Sénégal, la sélection du quiz paysage, le défilement de l’inspecteur et la sauvegarde ont été vérifiés. La fenêtre est laissée ouverte sur la composition paysage, avec le clip Ghana sélectionné à 4,5 s et une composition propre (dirty: false).

## Captures live

- [Galerie Quiz portrait](./live-quiz-gallery.png)
- [Inspecteur Ghana portrait](./live-quiz-inspector-ghana.png)
- [Indice CSS, couleurs et CTA portrait](./live-quiz-inspector-details.png)
- [Timeline portrait avec le clip Sénégal](./live-quiz-inspector-senegal-timeline.png)
- [Galerie présentant les deux formats](./live-quiz-landscape-gallery.png)
- [Inspecteur Quiz paysage](./live-quiz-landscape-inspector.png)
- [Indice CSS, couleurs et CTA paysage](./live-quiz-landscape-inspector-details.png)
- [Interface réelle après le rendu, clip Ghana sélectionné](./live-quiz-landscape-after-render.png)
- [État final de la fenêtre, Ghana sélectionné à 4,5 s](./live-quiz-landscape-final-state.png)
- [Composition de contrôle affichée après l’éclatement](./live-quiz-unpack-layers.png)
- [Ancien état de fenêtre avant le rendu](./live-quiz-landscape-current-window.png)

La capture réelle après rendu est une image egui du 15 novembre 2026, SHA-256 3c0dd93d9f369f3793a95c6c417d5b84d7c13ce8a49728e006edf5bd1146fca9. Elle montre l’Inspecteur Quiz, le Ghana sélectionné, la composition 16:9 et le clip sélectionné sur la timeline. Le statut Desktop confirme la révision 2, le curseur à 4 500 000 µs, le PID 84764, l’aperçu terminé et dirty: false.

La capture finale [live-quiz-landscape-final-state.png](./live-quiz-landscape-final-state.png) confirme l’état laissé ouvert : composition paysage, clip Ghana sélectionné, inspecteur visible, curseur 4 500 000 µs, révision 2 et dirty: false. Son SHA-256 est b326bc481ef732166dcea9922b5ade24905078c7ef3578bf752ba2e05bcf4ebf.

## Éclatement du clip — vérification de commande

Une composition de contrôle séparée, `2b1aabcf-a00a-4ca9-b465-0f7636ef707c` (« Cas pratique Quiz Ghana - unpack »), a reçu le quiz Ghana puis l’opération métier `unpack`. La vérification en lecture seule de la révision 2 constate 16 `TextClip`, zéro `QuizClip`, un groupe lié de 16 identifiants correspondant exactement aux clips natifs, 88 keyframes et un indice CSS procédural. Les couches se répartissent sur `V_Fond` (1), `V_Indice` (1), `V_Questions` (4) et `V_Options` (10). Le rapport détaillé et les empreintes sont dans [unpack-verification.json](./unpack-verification.json); la composition rechargée dans Desktop est visible dans [live-quiz-unpack-layers.png](./live-quiz-unpack-layers.png).

La composition décomposée a été rechargée et affichée dans l’interface; la capture liée montre les 16 éléments de timeline. Le clic du bouton **Éclater en calques sur la timeline** n’est pas attesté : cette preuve porte sur l’exécution de la commande métier et l’état sauvegardé.

## Rendu ciblé Pixi — preuve visuelle

La requête reproductible est [rendu-pixi-preview-request.json](./rendu-pixi-preview-request.json) et son rapport natif est [rendu-pixi-report.json](./rendu-pixi-report.json). Le run corrigé ae731257-aa5e-440b-b015-d0db29bf574f a utilisé la révision 2 sur l’intervalle 0–9 s, avec des captures ciblées à 0, 1, 4,5 et 8,5 s. Le rapport est marqué completed.

- Moteur : PixiJS 8.19.0, WebGL 2 et WebCodecs H.264 Baseline.
- Sortie de prévisualisation : 800 × 450, 30 i/s, 270 images, 9 s, sans piste audio. La prévisualisation est mise à l’échelle depuis la composition 1920 × 1080; ce n’est pas un export final pleine définition.
- [Vidéo de prévisualisation de 9 s](./rendu-pixi-paysage-quiz-9s.mp4), SHA-256 c7fd9da7e52b093bcf3999b764650b0a0f1724dfa1292ded4480fddd60db4a99.
- [Image à 4,5 s — drapeau Ghana et choix](./rendu-pixi-paysage-choix-4-5s.png), SHA-256 5c07e697cb8fafbd468cf65ba26baa0128bc70684fef7cbfcb3e817837eb16d5.
- [Image à 8,5 s — réponse Ghana révélée](./rendu-pixi-paysage-reponse-8-5s.png), SHA-256 97168509dbde4fd84ec7bf673e1df64b6eaacde977afacce65e778e7617b9007.
- Le second run, [rendu-pixi-portrait-report.json](./rendu-pixi-portrait-report.json), couvre la composition portrait 9:16, révision 7, du clip Ghana de 8 à 17 s. Il produit 450 × 800 à 30 i/s, 270 images et 9 s; sa requête est [rendu-pixi-portrait-preview-request.json](./rendu-pixi-portrait-preview-request.json).
- [Vidéo de prévisualisation portrait de 9 s](./rendu-pixi-portrait-ghana-9s.mp4), SHA-256 a5b7362ab85d0d222073223cb011df54f17208128ab3595c3d115e79ada104a2.
- [Image portrait à 9,5 s — drapeau et choix](./rendu-pixi-portrait-choix-9-5s.png), SHA-256 ce16fb7f871e608969c99b4ec8cdfc9d35ac5e1270bd61ae6eae8a1eb249c921.
- [Image portrait à 16,5 s — réponse révélée](./rendu-pixi-portrait-reponse-16-5s.png), SHA-256 e07cad805b67d0931ad0c870501a6c522ac25c0791cb34f5b10a5140aa19a0c1.

Le premier rendu de contrôle avait un cadre d’indice vide. L’audit a corrigé l’ordre du masque Pixi et de son contenu; les deux nouveaux runs prouvent que le drapeau CSS est maintenant visible en 16:9 et 9:16. À 8,5 s en paysage et 16,5 s en portrait, A — Ghana apparaît en vert, B et C sont atténués, avec l’explication et le CTA du clip. Aucune image externe n’a été importée.

## Limites restantes

Cette preuve établit un rendu réel Pixi et des interactions réelles dans l’interface. L’opération métier d’éclatement est validée sur une composition distincte; le clic du bouton dans l’inspecteur n’est pas encore attesté. L’export final pleine définition, la lecture dans le lecteur de la timeline, le scrubbing interactif et le rendu HyperFrames de bout en bout restent à vérifier. L’aperçu vidéo historique de la vue Montage vidéo reste noir faute de vidéo source; il est distinct de la prévisualisation ciblée Pixi produite ici.

Le runtime CEF 154.0.34 utilisé pour le rendu a été repris depuis un autre worktree local et validé par l’application. Il est ignoré par Git et n’est pas inclus dans le livrable source. Aucun média d’indice, contenu de production ni identité CapCut n’a été importé ou modifié.
