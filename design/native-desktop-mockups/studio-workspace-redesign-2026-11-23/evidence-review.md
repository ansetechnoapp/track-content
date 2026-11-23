# Vérification des maquettes, du code et des captures

Date : 23 novembre 2026. Les captures finales proviennent du même exécutable `gui-diagnostics`, SHA-256 `2c6607b2784a07d40d079676bdc28f3edf16e46b135616b50f1558de701ecbb3`, avec des profils temporaires et des fixtures synthétiques. Huit destinations ont été capturées à 1280 × 820 et à 980 × 680. Les manifestes indiquent `fixtureRevisionUnchanged: true`, `actionParityTested: false` et `releasePackageTested: false`.

## Code et capture

| Vue | Observation vérifiée |
|---|---|
| Montage vidéo | Onglets locaux, panneau Médias, aperçu, Inspecteur et trois pistes visibles. Deux médias de fixture sont marqués **FICHIER INTROUVABLE**; le lecteur indique **Préparation…**. |
| Timeline | Panneau Médias, aperçu, Inspecteur et timeline multipiste restent visibles en large et compact. Les médias absents appartiennent à la fixture. |
| Texte | Script, repères, aperçu, Inspecteur et timeline sont présents. La rangée de zoom est bornée à 26 points; règle et piste restent visibles à 1280 × 820 et 980 × 680. Le rognage du texte d’aperçu vient du contenu synthétique. |
| Audio | Sources, onglets, filtres, aperçu, console de mesure et pistes audio sont visibles. Les clips audio et noms affichés sont synthétiques. |
| Visuels | Galerie, ajout de référence, aperçu, détails et timeline sont visibles; en compact, le panneau PiP reste dans la zone disponible. La carte de paysage est une fixture locale générée. |
| Rythme | Les modes et commandes de génération, aperçu et inspecteur restent liés au contexte Composition; les pistes et clips de la fixture sont visibles. |
| Frame sélectionnée | L’état sans image de conception, l’espace de commentaires et l’état du montage vide restent dans les limites du viewport. |
| Lecteur vidéo | Mire couleur synthétique, commandes de lecture et commentaire sont visibles. « Indexation des images… » est un état diagnostique. |

Les libellés et états visibles ont été rapprochés de leurs propriétaires Rust dans `native/track-content-desktop/src/app`. Ces captures contrôlent la géométrie et les pixels du framebuffer; elles ne démontrent pas le fonctionnement des actions.

## Correction de la timeline Texte

Dans la vue Texte, les contrôles de zoom utilisaient une disposition centrée sur toute la hauteur restante du panneau. Cela plaçait les contrôles au milieu et rejetait la règle sous le viewport. Leur rangée utilise maintenant une hauteur fixe de 26 points. Le build a réussi, puis les 16 PNG ont été recapturés sur le binaire résultant. La capture compacte montre la règle et la piste Texte entièrement dans le viewport.

## Registre de projets partiellement lisible

L’erreur de la capture utilisateur (« Identité canonique absente ou dupliquée dans 9142374733978 ») interrompait toute la lecture canonique. Si SQLite ne contenait pas encore de cache, le sélecteur affichait alors zéro projet malgré d’autres dossiers valides. Le chargement destiné à l’affichage récupère maintenant les identités valides, les fusionne avec le cache et garde le message d’erreur. Le précontrôle de synchronisation reste strict et refuse toujours d’écrire tant que le doublon ou l’identité manquante existe.

Le dossier `project/9142374733978` n’existe pas dans le workspace vérifié, qui contient les dossiers canoniques `00000001` à `00000016`; son `Info.md` réel n’a donc pas été modifié. Le build confirme la compilation de ce parcours, mais l’erreur exacte de la machine de la capture reste à corriger dans son registre source pour faire disparaître l’avertissement.

## Maquettes et limites

Les maquettes déterministes sous `proposal/` reflètent le rail persistant, les titres de vue et les panneaux proposés; le concept ImageGen reste séparé et ne sert pas de référence d’exactitude. Les captures présentent des fixtures diagnostiques, des médias introuvables ou synthétiques, une planche de conception vide et une mire vidéo. Le Desktop vivante n’était pas ouverte. Les clics, raccourcis, glisser-déposer, focus, fenêtre redimensionnée librement, DPI, WebView2 et package Release ne sont pas validés. La parité d’actions n’a pas été testée et aucun projet utilisateur n’a été chargé.
