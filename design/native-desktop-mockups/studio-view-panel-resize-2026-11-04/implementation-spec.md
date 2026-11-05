# Redimensionnement des panneaux des autres vues du Studio — 4 novembre 2026

## Inventaire avant code

- **Montage vidéo** : deux poignées existent déjà entre Médias/Aperçu et Aperçu/Inspecteur.
- **Frame sélectionnée** : la séparation scène/commentaires est draggable, mais la largeur manuelle n’est pas relue sous 1 100 points. Dans la scène, Frame et Planche sont côte à côte sans poignée.
- **Lecteur vidéo** : la séparation lecteur/revue est draggable, mais la largeur manuelle n’est pas relue sous 1 100 points.
- **Timeline** : Médias/Calques et Inspecteur peuvent être ouverts autour de l’aperçu; leurs largeurs sont automatiques. La hauteur de la timeline basse est déjà réglable.
- **Texte & audio** : Script/Aperçu/Inspecteur sont côte à côte en large et changent de panneau en compact. La hauteur de la partition temporelle est déjà réglable.
- **Visuels du script** : Script, Recherche et Timeline dédiée sont des onglets exclusifs; aucun séparateur de colonnes comparable n’existe.

La capture de référence **Texte & audio** vient de la fixture synthétique large du 2 novembre. Pour **Timeline**, la référence est la proposition archivée avec Médias et Inspecteur ouverts; elle illustre le rapport des colonnes, mais ne prétend pas être une capture du build courant. Les références et l’overlay avant code sont sous `baseline/` et `mockup/`.

## Comportement cible

Les séparateurs verticaux des vues qui ont des colonnes latérales deviennent glissables à la souris lorsque les deux panneaux tiennent côte à côte. Chaque geste règle uniquement le panneau directement visé; l’aperçu ou le panneau de scène absorbe la variation. Le même composant donne une zone de prise de 16 points, le curseur horizontal, un nom accessible, une infobulle et deux traits au repos/au survol. Les largeurs manuelles sont conservées séparément par vue pendant la session, clampées quand l’espace disponible change et restaurées quand il s’élargit.

- **Frame sélectionnée** : conserver le séparateur scène/commentaires; ajouter la prise entre Frame et Planche lorsque ces deux panneaux sont côte à côte. Chaque prise disparaît lorsque ses propres panneaux s’empilent.
- **Lecteur vidéo** : conserver et rendre fiable la prise lecteur/revue à toutes les largeurs côte à côte.
- **Timeline** : rendre réglables les panneaux Médias/Calques et Inspecteur quand ils sont ouverts. Garder la hauteur de timeline basse indépendante.
- **Texte & audio** : rendre réglables Script et Inspecteur; Aperçu absorbe les changements. Garder les onglets compacts; une poignée verticale apparaît seulement lorsque les trois colonnes tiennent.
- **Visuels du script** : ne pas ajouter de séparateur; la vue est organisée en onglets exclusifs et n’a pas de colonnes latérales.

Les écarts avant code sont matérialisés dans `mockup/text-audio-wide-hover.png` et `mockup/timeline-media-inspector-open-hover.png`. Les traits cyan représentent uniquement le survol des poignées prévues.
