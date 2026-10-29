# Commandes de piste — rôles, correction et audit — 29 octobre 2026

## Résultat

L’audit initial a montré que les pictogrammes de la capture étaient peints, mais que le cadenas, l’œil, le haut-parleur et le menu n’avaient pas de cible de clic ni d’état fonctionnel. La composition ne stockait pas non plus le verrouillage, la visibilité ou la sourdine. Ces commandes sont maintenant reliées à l’état de la composition, au lecteur et au rendu exporté.

La capture [post-build à 1920 × 1080](post-build/audit-2026-10-29-01/editing-studio-timeline.png) a été inspectée après compilation, sur une fixture synthétique. Le [manifeste de capture](post-build/audit-2026-10-29-01/snapshots.json) consigne le binaire et son empreinte. Cette preuve confirme le rendu et le placement des icônes; elle ne simule pas les clics dans la fenêtre native.

## Rôle de chaque élément

| Élément | Fonction | Portée |
|---|---|---|
| Trois traits | Repère visuel d’une piste mixte (vidéo, image, texte ou audio). | Décoratif, sans action. |
| Cadenas | Verrouille ou déverrouille les clips de la piste. | Bloque ajout/import, coupe, déplacement, transfert, rognage, suppression, images-clés et édition dans l’inspecteur. La sélection de piste reste possible. |
| Œil | Masque ou réaffiche le contenu visuel. | Affecte vidéo, image et texte dans l’aperçu et l’export; ne coupe pas le son. |
| Haut-parleur | Coupe ou réactive le son de la piste. | Affecte les clips audio et l’audio intégré aux vidéos dans l’aperçu et l’export; ne masque pas les visuels. |
| … | Ouvre les actions de la piste. | Renommer, déplacer vers le haut/bas, supprimer une piste vide si au moins une autre piste reste. |

Chaque commande actionnable a sa propre zone de clic, son nom sémantique et une infobulle qui décrit l’action suivante. Un clic sur un contrôle sélectionne aussi sa piste. Les états sont enregistrés et annulables. Les compositions précédentes sont migrées vers le schéma 6 avec les valeurs visibles, déverrouillées et sonores par défaut.

## Corrections apportées

- Ajout des états `locked`, `visible` et `muted` aux pistes, à leur sérialisation et au manifeste du lecteur.
- Connexion des quatre commandes de l’en-tête à leurs actions; le marqueur à trois traits reste non-actionnable.
- Application du verrou aux éditions de clips, aux transferts, aux imports directs par l’interface et par la commande CLI, ainsi qu’aux imports/enregistrements qui se terminent après un changement de piste.
- Application de la visibilité au lecteur et au moteur d’export; application de la sourdine au mix du lecteur et au rendu.
- Ajout du menu de renommage, réordonnancement et suppression explicite des pistes vides. Les pistes vides ne sont plus effacées automatiquement à l’ouverture ni après le déplacement du dernier clip.
- Conservation des modifications annulables et des règles de migration des compositions existantes.

## Vérifications effectuées

- **Clics egui simulés :** les événements pointeur sur le cadenas, l’œil et le haut-parleur changent indépendamment leurs états, puis les rétablissent; un clic sur l’ellipse ouvre le menu et sélectionne sa piste. Les tests sont dans `track_controls.rs`.
- **Rust :** `cargo test --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml` — 606 réussis, 0 échec, 3 ignorés.
- **JavaScript :** les tests du moteur de composition et du lecteur passent — 27 réussis.
- **Rendu :** le snapshot post-build montre les commandes dans l’en-tête de piste et leur disposition dans la timeline à 1920 × 1080.
- **Verrouillage et pistes vides :** les tests couvrent les éditions et transferts refusés sur piste verrouillée, l’insertion CLI, les groupes liés, le maintien des pistes vides et leur suppression explicite.
- **Aperçu/export :** les tests couvrent l’application de la visibilité et de la sourdine aux clips et à l’audio.

## Limites restantes de cette vérification

Le menu est relié à des éditions annulables et ses règles de suppression sont couvertes par les tests du modèle. Le test egui vérifie l’ouverture du popup, mais ses entrées **Renommer / Déplacer / Supprimer** n’ont pas été activées dans une fenêtre native. Le diagnostic de framebuffer est en lecture seule; aucun clic ni test clavier dans une fenêtre de production, et aucun essai avec le paquet de production, ne sont revendiqués. La capture utilise des médias synthétiques et ne vérifie pas les pixels du lecteur WebView2/CEF.
