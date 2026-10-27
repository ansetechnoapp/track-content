# Prompts — dossier `00000013`

Projet : Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi  
Générateur d’images utilisé : outil imagegen intégré à Codex  
Générateur vidéo : non requis à cette étape; aucun prompt vidéo n’a été lancé.

## Références et continuité

- Les vidéos YouTube citées dans [plan.md](./plan.md) sont des références de narration, de cadrage et de rythme uniquement. Elles n’ont pas été téléchargées ni intégrées au projet.
- Le premier visuel est l’image-guide originale : `production/source-frames/frame-01.png`.
- Les autres visuels utilisent cette image comme référence de continuité : jeune adulte à peau olive, cheveux noirs courts et bouclés retenus par un bandeau de lin rouge terre cuite, tunique ocre, tablier clair poudré de farine.
- Direction commune : illustration peinte à l’encre et à la gouache, texture papier, objets crédibles pour Pompéi, palette terre cuite/ambre/ivoire ponce/charbon, ombres bleu-vert discrètes; cadre paysage 16:9.
- Exclure tout texte, lettres, nombres, bulles, logos et filigranes de l’image générée. Les cartons français sont composés séparément dans `production/typography/`.

## Prompt image commun

Pour une image 2 à 12, utiliser ce bloc, joindre `production/source-frames/frame-01.png` comme référence, puis ajouter la description correspondante ci-dessous :

```text
Single original 16:9 landscape frame for the same short silent illustrated historical video. Preserve the exact same young adult Roman apprentice baker from the reference: warm olive skin, short dark curly hair tied back with a muted rust-red linen headband, dusty ochre tunic, pale flour-marked apron. Match painterly hand-inked graphic novel / gouache illustration, tactile surface, Roman Pompeian material culture, terracotta, amber, pumice ivory and charcoal, small muted teal shadows. No text, lettering, numerals, captions, speech bubbles, borders, logos or watermark. Clear cinematic composition, one readable action, educational historical storytelling, not photorealistic.
```

## Prompts image par frame

Garder une seule image distincte par rang; joindre l’image-guide selon le bloc ci-dessus. Le rendu `v2` remplace les compositions initiales des frames 5 et 9 parce qu’elles étaient trop proches de l’ouverture.

1. **Ouverture** — Create a single original 16:9 landscape storyboard keyframe. Pompeii in 79 CE, inside an ancient bakery at dawn: the apprentice baker grinds grain at a large lava-stone mill turned by a donkey. Medium-wide composition; warm oven deeper in the room; angled morning light and flour dust. No lettering or marks.
2. **La meule** — Close three-quarter view of golden grain pouring from a shallow basket into a Roman lava-stone mill; the apprentice guides the grain, donkey and wooden beam soft in the background. Make grain and turning stone the focal point; leave upper-left negative space.
3. **La pâte** — The apprentice folds and shapes round dough on a heavy wooden worktable, flour-dusted hands in focus, formed loaves visible and oven light behind.
4. **Le four** — The apprentice reaches with a long wooden peel toward a glowing Roman brick oven to retrieve several round loaves; one clear diagonal from peel to bread.
5. **Le tremblement — version retenue** — Medium close-up inside the bakery; utensils and an oil lamp swing on diagonal arcs, flour spills from a shelf, a shallow bowl quivers and a dough ball rolls. The apprentice turns toward the doorway. No mill or donkey, no collapse, no injury.
6. **Le Vésuve** — From the bakery doorway, the apprentice looks toward Vesuvius and a tall, pine-shaped plume above distant Pompeian rooftops. Profile visible; no modern details.
7. **Pierre ponce** — Sparse pale pumice and small lapilli strike the street and stone threshold; the apprentice reaches to pull a basket inside. Keep the fall legible, not a blizzard.
8. **Accumulation** — Across Pompeian rooftops, pumice and lapilli build on red tiles and ledges; the apprentice and a neighbor carry baskets in the foreground under a gray sky. No pyroclastic flow yet.
9. **Toiture sous pression — version retenue** — Interior roof-level view; pale porous stones press on red roof tiles; a thick timber crossbeam visibly bows, a plaster crack and dust fall. The apprentice looks up below it. No mill or donkey, no collapse and no injuries.
10. **Vers la rue** — At the bakery doorway, the apprentice protects a bread basket and steps toward the street as pumice collects on the threshold; several townspeople move toward an open square.
11. **Raccord pain / pierre** — Symbolic close-up on a wooden table: one warm round loaf beside several pale porous pumice stones, the apprentice’s floury hand nearby. Simple tactile composition; oven glow at the edge.
12. **Conclusion** — Calm wide image after the fall quiets: bakery threshold in foreground with one loaf and pale pumice; Pompeian rooftops and Vesuvius in muted sky. The apprentice is a small silhouette moving toward distant people. No bodies or visible death; leave upper-left negative space.

## Prompts vidéo

**Non requis** avant la validation de la planche. Les mouvements proposés sont décrits beat par beat dans [production/storyboard.md](./production/storyboard.md); ils seront réalisés au montage si la voie disponible est qualifiée. Pas de voix, musique ou effets pour cette première passe.
