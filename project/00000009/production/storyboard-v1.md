# Storyboard v1 — Une minute pour commencer

## Décision de réalisation

- Durée : 60 s, 30 i/s.
- Cadre : 9:16, proposition de production en l’absence de canal confirmé.
- Narration : artefact `voice-narration-2e358b50-8e04-42aa-8a69-9c8f3063f74f`, voix Vivienne, durée 42,89 s; décision `approved` enregistrée.
- Visuels : création originale Canvas, sans image ni vidéo empruntée. Le connecteur de recherche média Sites/Pexels/Pixabay n’est pas exposé dans cette session.
- Mouvement : point lumineux suivi d’un trait continu, décliné en orbite, écriture, respiration, choix, puis chemin et ouverture lumineuse.
- Audio : narration seule; le rendu prolonge l’image animée jusqu’à 60 s, conformément au choix de l’utilisateur. Aucun SRT provisoire n’est utilisé (134 repères pour 136 mots canoniques).

## Découpage

| Temps | Passage sonore / fonction | Image et mouvement |
|---|---|---|
| 00:00–00:08,79 | L’attente et ses raisons | Typographie ample « Tu attends d’être prêt ? »; énergie, temps et doutes entrent à leur repère; le point se heurte à « rester immobile ». |
| 00:08,79–00:19,38 | Réduire l’objectif | « Ne change pas toute ta vie » puis « une seule chose »; document, chaussures et première phrase entrent vers 12,86 s, 14,15 s et 15,32 s. |
| 00:19,38–00:27,84 | Agir pendant une minute | Anneau respirant « 60 secondes »; les repères « Respire », « premier geste », « suivant » et « tu avances » suivent les entrées vocales. |
| 00:27,84–00:33,01 | Choisir la minute qui vient | « 6 mois » est remplacé par « 1 minute »; un geste unique devient sélectionnable et le trait se prolonge. |
| 00:33,01–00:42,60 | Reconnaître le début et recommencer | Porte lumineuse et mots « Un début », « Recommence demain », « Pas parce que tu te sens prêt », puis « Parce que tu as déjà commencé ». |
| 00:42,60–01:00,00 | Conclusion visuelle approuvée | Le point franchit l’ouverture; « Tu as déjà commencé », « Une minute », « Un geste », puis « Commence maintenant » apparaissent sur une trajectoire animée jusqu’au dernier photogramme. |

Les principales entrées sont calées sur `word_cues` de l’audit audio, complétées par `silencedetect` à −38 dB. L’audit ne couvre que 134 des 136 mots; ces repères servent au placement graphique, jamais à fabriquer un SRT ou des sous-titres synchronisés.

## Finition à contrôler sur le MP4

- Lisibilité des accents français, de la ponctuation et des trois gestes.
- Raccords aux changements de passage; vérifier le mouvement avant et après chaque frontière, surtout 38,34 s et 42,89 s.
- Aucun arrêt d’image pendant la conclusion; progression du point, de l’ouverture et de l’anneau visible jusqu’à 60 s.
- Vérifier le montage muet, puis le son, et confirmer la durée, le H.264/AAC, la résolution et la cadence par FFprobe.
