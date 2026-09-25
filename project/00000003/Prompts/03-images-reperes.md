# Ordre des douze images repères par clip de 8 secondes

Chaque fichier de scène contient 12 prompts image distincts. Produire ou réutiliser les images dans cet ordre; les repères sont espacés de deux tiers de seconde et couvrent le clip jusqu’à son approche de fin :

| Repère | Temps | Usage |
|---:|---:|---|
| FRAME-01 | 0,00 s | Départ du clip. |
| FRAME-02 | 0,67 s | Progression intermédiaire 1 sur 10. |
| FRAME-03 | 1,33 s | Progression intermédiaire 2 sur 10. |
| FRAME-04 | 2,00 s | Progression intermédiaire 3 sur 10. |
| FRAME-05 | 2,67 s | Progression intermédiaire 4 sur 10. |
| FRAME-06 | 3,33 s | Progression intermédiaire 5 sur 10. |
| FRAME-07 | 4,00 s | Progression intermédiaire 6 sur 10. |
| FRAME-08 | 4,67 s | Progression intermédiaire 7 sur 10. |
| FRAME-09 | 5,33 s | Progression intermédiaire 8 sur 10. |
| FRAME-10 | 6,00 s | Progression intermédiaire 9 sur 10. |
| FRAME-11 | 6,67 s | Progression intermédiaire 10 sur 10. |
| FRAME-12 | 7,33 s | Repère proche de la fin; le clip se termine à 8,00 s. |

Le clip complet dure 8,00 secondes; le dernier repère image est à 7,33 secondes, près de la fin. Les douze images ne sont pas douze clips : elles illustrent la progression d’un seul clip.

Chaque image doit être générée comme un fichier distinct, jamais comme une grille ou une planche-contact. Utiliser l’image précédente comme référence lorsque Flow le permet. Garder le lieu, l’architecture, les vêtements, la lumière et la caméra cohérents.

Si Flow ne permet pas de joindre les douze références simultanément, suivre l’interface réelle de Flow et utiliser les autres prompts comme références successives, sans supprimer de prompt du fichier. Ne pas contourner les contrôles de Flow.

Les descriptions des images et le prompt vidéo correspondant sont regroupés dans le même fichier de scène. Voir [l’index des scènes](./04-prompts-videos.md).
