# Preuve du cas pratique Quiz Ghana — 15 novembre 2026

Ce dossier rassemble les captures d’une vraie session de l’application native et ses paramètres de test. Les captures `live-*.png` viennent du framebuffer egui de la fenêtre ouverte. `editing-studio-montage-video.png` est une ancienne capture diagnostique préremplie : elle montre un état, mais ne prouve aucune interaction.

## Cas joué dans l’interface

- Profil isolé : `C:\Users\kevin\AppData\Local\Temp\track-content-quiz-practice-20261115-a54cd902\TrackContent\Desktop`.
- Projet local de pratique : `projet-53e2f1a9-0b11-4804-a8b3-719e3f42a6aa` (« Cas pratique Quiz Ghana »), conservé localement avec liaison CapCut bloquée et statut non vérifié.
- Composition portrait : `0b187c76-a387-45db-8afd-a4eefb2da3e7`, 1080 × 1920, révision 7. Le clip Ghana commence à 8 s, dure 9 s et utilise le CTA édité `Tu avais bon ? Commente ta réponse : A, B ou C.`. Le second clip Sénégal commence à 17 s.
- Composition paysage : `7221cf68-06e8-4beb-936d-0b1c7262fc13`, 1920 × 1080, révision 2. `Scanner national` a été déposé depuis la galerie et sauvegardé au premier temps image (66 667 µs); le clip Ghana `73dae9f8-d282-4c74-8482-3fefb64f2f38` dure 9 s, avec Ghana correct en A.
- La fenêtre a été pilotée avec `agent-control.mjs`; sélection, changement de preset, drag/drop, déplacement du clip Sénégal, saisie CTA, défilement de l’inspecteur et sauvegarde ont été observés dans la session. L’app est restée ouverte sur la composition paysage, l’Inspecteur et le clip Ghana sélectionné.

## Captures live

- [Galerie Quiz portrait](./live-quiz-gallery.png)
- [Inspecteur Ghana portrait](./live-quiz-inspector-ghana.png)
- [Indice CSS, couleurs et CTA portrait](./live-quiz-inspector-details.png)
- [Timeline portrait avec le clip Sénégal](./live-quiz-inspector-senegal-timeline.png)
- [Galerie présentant les deux formats](./live-quiz-landscape-gallery.png)
- [Inspecteur Quiz paysage](./live-quiz-landscape-inspector.png)
- [Indice CSS, couleurs et CTA paysage](./live-quiz-landscape-inspector-details.png)
- [État courant de la fenêtre après le dernier snapshot — 1280 × 820](./live-quiz-landscape-current-window.png)

Le dernier snapshot est une capture native egui du 15 novembre 2026, SHA-256 `979589babdaf05b4ab0dd7f82cd95407009361719e77d3a34edc10ed1ac2ef08`. Elle montre en même temps le modèle, Ghana, la question, l’option A correcte, la durée de 9 s et le clip sélectionné sur la timeline. Le statut de session confirme le PID 20840, la composition paysage révision 2, le clip Ghana sélectionné et `dirty: false`.

## Limites de la preuve

Le test prouve l’ajout, l’édition, le déplacement et la sauvegarde des clips ainsi que l’accès aux réglages défilants dans l’interface. Il ne prouve pas l’exécution de la commande d’éclatement, le scrubbing image par image, la lecture ou l’export vidéo. L’aperçu du navigateur ne se lance pas : le runtime CEF 154 manque dans le build; le CLI HyperFrames est également absent. Les tests du renderer couvrent la géométrie et les contrats temporels du layout, pas une image de rendu finale.

Aucun média d’indice n’a été importé, aucune production ni identité CapCut n’a été modifiée. Les captures et montages de ce cas sont isolés du profil de travail normal.
