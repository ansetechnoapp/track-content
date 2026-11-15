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
- [Ancien état de fenêtre avant le rendu](./live-quiz-landscape-current-window.png)

La capture réelle après rendu est une image egui du 15 novembre 2026, SHA-256 3c0dd93d9f369f3793a95c6c417d5b84d7c13ce8a49728e006edf5bd1146fca9. Elle montre l’Inspecteur Quiz, le Ghana sélectionné, la composition 16:9 et le clip sélectionné sur la timeline. Le statut Desktop confirme la révision 2, le curseur à 4 500 000 µs, le PID 84764, l’aperçu terminé et dirty: false.

## Rendu ciblé Pixi — preuve visuelle

La requête reproductible est [rendu-pixi-preview-request.json](./rendu-pixi-preview-request.json) et son rapport natif est [rendu-pixi-report.json](./rendu-pixi-report.json). Le run 31ff5d54-a0a7-4138-b267-ea117527323f a utilisé la révision 2 sur l’intervalle 0–9 s, avec des captures ciblées à 0, 1, 4,5 et 8,5 s. Le rapport est marqué completed.

- Moteur : PixiJS 8.19.0, WebGL 2 et WebCodecs H.264 Baseline.
- Sortie de prévisualisation : 800 × 450, 30 i/s, 270 images, 9 s, sans piste audio. La prévisualisation est mise à l’échelle depuis la composition 1920 × 1080; ce n’est pas un export final pleine définition.
- [Vidéo de prévisualisation de 9 s](./rendu-pixi-paysage-quiz-9s.mp4), SHA-256 f746bcde5a6d450e07b7781190023fa31c8531e6e157b666abaca7e6ac1d0608.
- [Image à 8,5 s — réponse Ghana révélée](./rendu-pixi-paysage-reponse-8-5s.png), SHA-256 dab862c648865581469800e16e578f260f77cb97262486bd3c00eda2df9df2bd.

L’image de révélation montre A — Ghana en vert, B et C atténués, l’explication du drapeau et le CTA du clip. À 4,5 s, les trois réponses apparaissent encore sans révélation. Le cadre d’indice CSS est présent; aucune image externe n’a été importée.

## Limites restantes

Cette preuve établit un rendu réel Pixi et des interactions réelles dans l’interface. Elle ne valide pas l’export final pleine définition, la lecture dans le lecteur de la timeline, le scrubbing interactif, l’exécution de « Éclater en calques » ni le rendu HyperFrames de bout en bout. L’aperçu vidéo historique de la vue Montage vidéo reste noir faute de vidéo source; il est distinct de la prévisualisation ciblée Pixi produite ici.

Le runtime CEF 154.0.34 utilisé pour le rendu a été repris depuis un autre worktree local et validé par l’application. Il est ignoré par Git et n’est pas inclus dans le livrable source. Aucun média d’indice, contenu de production ni identité CapCut n’a été importé ou modifié.
