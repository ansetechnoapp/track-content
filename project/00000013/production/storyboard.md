# Storyboard de revue — « Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi »

**Version de conception :** 12 frames distinctes · 24 s · 16:9 · silencieux · aucune voix.

**État éditorial :** planche approuvée, révision 13.

**État du rendu :** aperçu local PixiJS de 24 s, 640 × 360, 60 i/s, sans audio; cette définition basse sert à la revue et ne constitue pas le master final. Le rendu final haute définition sera recalculé depuis les images sources après validation de l’aperçu.

## Partition des 24 secondes

| Temps | Frame | Texte à l’écran | Action et foyer du regard | Mouvement proposé après validation |
|---|---:|---|---|---|
| 00:00–00:02 | 01 | Petit repère : `POMPÉI · 79 APR. J.-C.`; titre : `POV : tu aides à la boulangerie.` | Plan d’ensemble : apprentie, meule, âne et four installent le lieu et le travail. | Très léger rapprochement vers la meule; le titre se stabilise avant la fin du beat. |
| 00:02–00:04 | 02 | `Tu fais tourner la meule.` | Le grain qui tombe est le premier foyer; la meule et son axe deviennent visibles. | Glissement court le long du grain; raccord par le cercle de la meule. |
| 00:04–00:06 | 03 | `Tu pétris. Tu enfournes.` | Mains, pâte et pains montrent une tâche concrète. | Pan latéral des mains à la pâte; garder les lettres stables. |
| 00:06–00:08 | 04 | `La fournée est presque prête.` | La pelle conduit vers la bouche orange du four. | Avancée douce le long de la pelle, puis maintien sur les pains. |
| 00:08–00:10 | 05 | `Puis, le sol tremble.` | Les ustensiles et la lampe penchent; farine et pâte bougent; l’apprentie réagit. | Secousse brève et contenue au début, puis retour au calme; pas de tremblement pendant toute la lecture. |
| 00:10–00:12 | 06 | `Le Vésuve entre en éruption.` | Depuis l’embrasure, regard et profil conduisent vers le panache lointain. | Coupe vers le volcan, rapprochement lent; ne pas agrandir artificiellement le panache. |
| 00:12–00:14 | 07 | `La pierre ponce tombe.` | Quelques pierres claires apparaissent sur le seuil; l’apprentie rentre son panier. | Reveal de quelques particules seulement, puis bref maintien pour lire. |
| 00:14–00:16 | 08 | `Les lapilli gagnent les toits.` | Les pierres s’accumulent sur les tuiles; les habitants transportent des paniers. | Pan lent sur les lignes de toiture, sans accélération de la chute. |
| 00:16–00:18 | 09 | `Leur poids fait céder les toits.` | Le regard découvre la poutre qui fléchit et la poussière; l’apprentie reste indemne. | Inclinaison vers la poutre, poussière très brève; aucune chute de plafond à inventer. |
| 00:18–00:20 | 10 | `Tu quittes l'atelier.` | La boulangerie s’ouvre sur la rue et d’autres habitants. | Recul ou travelling léger vers la rue; conserver la direction du regard. |
| 00:20–00:22 | 11 | *(aucun texte)* | Raccord de matière : pain rond et pierre ponce, moment de respiration sans phrase. | Rapprochement lent de 2–3 %; laisser les formes raconter le lien. |
| 00:22–00:24 | 12 | `Personnage fictif · éruption réelle.` | Retour large à la rue, au pain et au Vésuve; la fiction est explicitement distinguée du fait. | Élargissement discret puis maintien final; aucune image de victime. |

**Audio :** silence intégral pour cette première revue.

**Carton :** texte composé sur un bandeau sombre à accent terre cuite, dans une zone sûre basse; l’image-source reste sans texte. Les douze compositions avec bandeau sont les fichiers de revue du Studio.

**Ratio :** les images générées sont 1672 × 941 (paysage proche de 16:9); ce ratio est une proposition alignée sur les vidéos de référence.

## Répartition faits / fiction

- **Faits représentés :** les boulangeries pompéiennes comprenaient de grandes meules de lave et un four; les chutes de pierre ponce et de lapilli précèdent les effondrements de toitures; l’éruption a lieu en 79 apr. J.-C. Les références sont dans [plan.md](../plan.md).
- **Fiction déclarée :** l’apprentie, cette journée, les gestes et les réactions sont inventés. Le visuel de boulangerie est une reconstruction illustrative et ne revendique pas être un établissement précis attesté actif le jour de l’éruption.
- **Limites :** le film ne donne pas de jour exact en 79, ne fait pas de Pline un témoin dans la boulangerie et ne montre pas de courant pyroclastique pendant la phase de lapilli.

## Revue visuelle de la planche

- **Continuité :** mêmes cheveux sombres bouclés, bandeau rouge terre cuite, tunique ocre et tablier clair dans les douze images; palette et matière peintes cohérentes.
- **Progression :** travail → tremblement → panache → pierre ponce/lapilli → contrainte sur la toiture → sortie. Le motif rond meule/pâte/pain/pierre ponce porte les raccords.
- **Corrections effectuées :** les premières générations des frames 5 et 9 ressemblaient trop à l’image d’ouverture. Les versions `frame-05-v2.png` et `frame-09-v2.png` montrent respectivement le tremblement des objets et la poutre sous pression; seules ces versions remplacées entrent dans la planche.
- **À juger dans l’aperçu :** maintien des textes à 2 s, lisibilité réelle en mouvement, crédibilité des gestes de caméra et de la chute des pierres. Le MP4 d’aperçu est livré séparément; il n’est pas intégré à cette planche et ne constitue pas le master final.

## Fichiers

- Planches du Studio : `design-frames/scene-01/frame-01.png` à `frame-12.png`.
- Image-source sans bandeau : `source-frames/`.
- Superpositions typographiques : `typography/`.
- Aperçu vidéo de travail : [pompei-preview-c7c8288d.mp4](pixi-preview/renders/pompei-preview-c7c8288d.mp4), 640 × 360, 60 i/s, muet; le master haute définition reste à produire après validation.
- Planche contact pour aperçu rapide : `storyboard-preview.jpg`.
- Manifeste de dépôt de revue : `studio-review.json`.
- Prompts et continuité : [Prompts.md](../Prompts.md).
