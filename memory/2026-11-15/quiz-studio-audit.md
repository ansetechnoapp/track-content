# Audit et preuves du Studio Quiz — 15 novembre 2026

## Résultat de la reprise

L’intégration Quiz a été corrigée puis vérifiée dans une vraie fenêtre Desktop avec deux compositions d’essai. Le modèle, les commandes, les opérations de timeline et les contrats de layout sont couverts par les contrôles ciblés ci-dessous. Le parcours réel a aussi produit une prévisualisation Pixi de 9 secondes; l’export final pleine définition reste à valider.

## Corrections et portée

- `QuizClip` participe maintenant aux opérations de contenu et de timeline déjà utilisées pour les autres clips, dont le déplacement. Les régressions observées sur le déplacement et la visibilité des clips Quiz dans les vues Timeline ont été corrigées.
- Le premier rendu Pixi a révélé l’indice CSS vide. Le correctif place maintenant le masque graphique avant son contenu sur la display list et ne force plus renderable à false; le run corrigé montre les bandes et l’étoile du Ghana.
- L’Inspecteur s’ouvre sur un clip Quiz sélectionné, expose le modèle, le pays, la question, A/B/C, la bonne réponse, la durée, l’indice CSS, les couleurs, le CTA dédié et la commande d’éclatement. Le panneau Quiz reste dans le panneau gauche.
- La durée est bornée silencieusement entre 5 et 15 secondes. Le drapeau CSS est conservé comme indice par défaut et une image importée peut le remplacer.
- Les compositions acceptent les ratios exacts 9:16 et 16:9. Le paysage utilise un split-screen; les ratios non pris en charge sont rejetés.
- Le runner HyperFrames et le renderer Pixi gardent le calcul temporel déterministe et le nombre d’images adapté aux FPS rationnels. Les tests vérifient les contrats et la géométrie; le parcours Ghana ajoute une inspection d’images réelles du renderer Pixi.
- L’outil `agent-control` peut piloter les gestes souris, clavier et défilement de l’interface. Le CLI `input` déduit le contexte de destination actif avant d’envoyer l’action.

## Vérifications ciblées

- La première série Rust du binaire Desktop filtrée sur Quiz a donné **19 réussites, 0 échec**. À la recompilation de reprise, un helper de test de timeline hors Quiz a révélé un champ `voiceover_generation` manquant dans un fixture `AudioClip`; le champ a été ajouté. La nouvelle série ciblée a été interrompue avant la phase des tests pour respecter le seuil mémoire décrit dans les incidents ci-dessous; elle reste à relancer avec la réserve requise.
- `node --test tests/quiz-composition-contract.test.mjs` : **4 réussites, 0 échec**. Couvre la préparation 9:16/16:9, le split-screen HyperFrames, le compte d’images à FPS rationnels, la géométrie Pixi et l’ordre du masque d’indice.
- `node --check` réussit pour `composition-renderer.js`, `studio-hyperframes-scene.mjs`, `studio-hyperframes-composition-render.mjs` et `studio-composition-render.mjs`.
- Les sources Rust Quiz ont été formatées avec `rustfmt`; `git diff --check` ne signale pas d’erreur.
- `cargo build --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit. L’application Desktop de l’essai a été ouverte depuis ce build. Un avertissement préexistant signale `append_session_log` inutilisé dans `tools_web_workspace.rs`.
- La suite Rust complète n’a pas été relancée après la prise en charge du paysage. Lors du passage précédent, elle a donné **993 réussites, 4 échecs et 4 tests ignorés** : trois échecs déterministes dans des zones hors Quiz déjà modifiées, et un échec EOF/TCP qui réussissait à la relance isolée. Ces résultats ne sont pas présentés comme une suite verte.
- Deux runs `editing-studio text-audio preview` ont terminé avec le statut `completed` : paysage 16:9, révision 2, run ae731257-aa5e-440b-b015-d0db29bf574f, 800 × 450; portrait 9:16, révision 7, run fad16bc9-2b0d-44ad-89a2-21507349581a, 450 × 800. PixiJS 8.19.0/WebGL 2/WebCodecs H.264 a produit 270 images à 30 i/s pendant 9 s pour chaque composition. Les images inspectées confirment le drapeau CSS et la révélation de Ghana dans les deux ratios; les options incorrectes sont atténuées et le CTA apparaît. Rapports, requêtes, PNG et MP4 sont conservés dans le dossier du cas pratique.
- L’opération métier `unpack` a aussi été exécutée dans la composition de contrôle `2b1aabcf-a00a-4ca9-b465-0f7636ef707c`, révision 2. La lecture SQLite en mode read-only confirme 16 `TextClip`, 0 `QuizClip`, 1 groupe lié couvrant exactement les 16 identifiants, 88 keyframes et 4 pistes de couches. Le rapport et la capture de la composition rechargée sont dans [pratique-ghana](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/README.md). Le bouton UI lui-même n’est pas attesté comme cliqué.

## Parcours réel dans Desktop

Le test utilise le profil synthétique isolé C:/Users/kevin/.track-content/worktrees/a54cd902a1e72c36/TrackContent/Desktop, distinct du profil normal. Les fichiers de projet locaux sont sous C:/Users/kevin/AppData/Local/Temp/track-content-quiz-practice-20261115-a54cd902/Projects. Le projet projet-53e2f1a9-0b11-4804-a8b3-719e3f42a6aa est local et sa liaison CapCut reste bloquée/non vérifiée.

1. En portrait, la composition `0b187c76-a387-45db-8afd-a4eefb2da3e7` (1080 × 1920, révision 7) contient le clip Ghana à 8 s, durée 9 s, CTA modifié, puis le clip Sénégal déplacé à 17 s. Le preset Sénégal a été appliqué depuis la galerie.
2. En paysage, la composition `7221cf68-06e8-4beb-936d-0b1c7262fc13` (1920 × 1080, révision 2) contient le clip `73dae9f8-d282-4c74-8482-3fefb64f2f38`, inséré par drag/drop de Scanner national et sauvegardé au premier temps image (66 667 µs). L’inspecteur confirme Ghana, le choix A et 9 s.
3. Le défilement de l’inspecteur a révélé l’indice CSS, les couleurs, le CTA et le bouton d’éclatement. Le statut de session au dernier snapshot indique `dirty: false`, le clip Ghana sélectionné et le processus Desktop actif.

Les captures et les détails reproductibles sont dans [le dossier du cas Ghana](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/README.md), notamment [l’inspecteur 16:9](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/live-quiz-landscape-inspector.png), [l’interface avec le quiz sélectionné](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/live-quiz-landscape-after-render.png), [le drapeau avant révélation](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/rendu-pixi-paysage-choix-4-5s.png), [la réponse à 8,5 s](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/rendu-pixi-paysage-reponse-8-5s.png) et [la prévisualisation MP4](../../design/native-desktop-mockups/quiz-template-studio-2026-11-15/pratique-ghana/rendu-pixi-paysage-quiz-9s.mp4). Le rapport vérifiable et la requête utilisée sont joints dans ce dossier.

## Limites restantes

- Le runtime CEF 154.0.34 était absent du dossier initial du build; une copie locale compatible a été reprise depuis un autre worktree puis vérifiée par l’application. Ce runtime est ignoré par Git et n’est pas un changement de source livrable.
- Le rendu ciblé Pixi est vérifié, mais sa sortie 800 × 450 est une prévisualisation mise à l’échelle, pas un export final 1920 × 1080. La vue historique Aperçu du montage reste noire sans source vidéo; elle est distincte du renderer de composition.
- Le scrubbing interactif et la lecture dans le lecteur de la timeline n’ont pas été testés. L’opération métier d’éclatement est validée sur une composition de contrôle; le clic du bouton UI n’est pas attesté. Le rendu HyperFrames n’a pas été exécuté de bout en bout.
- Aucun média d’indice optionnel, contenu de production ou identité CapCut n’a été importé ou modifié.

## Incidents d’outillage observés

- Une tentative de capturer la sortie du CLI natif au moyen du pipeline/redirection PowerShell a fermé prématurément le flux stdout et déclenché un panic d’écriture après la création de la composition de contrôle. La composition était bien persistée et a été relue depuis SQLite; les commandes suivantes ont été exécutées avec la sortie native directe, sans capture PowerShell. Il s’agit d’une méthode d’invocation, pas d’une défaillance du modèle Quiz.
- Le raccourci `agent-control.mjs quiz-apply` a refusé le projet de démonstration local parce qu’il n’existe pas dans le registre canonique actif. Le garde a empêché toute écriture. Les opérations de démonstration doivent rester dans le profil isolé et respecter la frontière du registre; la vérification de l’éclatement repose sur la composition locale déjà créée et son payload relu en lecture seule.
- Une capture Desktop a dépassé le délai standard pendant le chargement de la composition de contrôle; une requête snapshot avec délai explicite de 60 s a ensuite abouti. La session est restée vivante.
- La recompilation du binaire de tests après ajout du champ manquant au fixture a atteint un pic mesuré d’environ 4,8 Gio pour `rustc`; la mémoire libre est descendue à 7,2 Gio contre un minimum projet de 8 Gio. Le processus a été interrompu avant l’exécution des tests et la mémoire libre est remontée à 10,5 Gio. Le correctif du fixture est en place, mais la nouvelle suite ciblée reste non vérifiée.

Le worktree contient de nombreuses modifications préexistantes sans rapport avec Quiz. Elles ont été préservées; aucun nettoyage général ni commit n’a été effectué.
