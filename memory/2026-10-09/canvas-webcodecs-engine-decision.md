# Décision : moteur de composition Canvas 2D + WebCodecs

Date : 9 octobre 2026  
Statut : méthode officielle adoptée; intégration au runner natif en attente.

## Choix

Track Content adopte **Canvas 2D + WebCodecs H.264 dans Chrome Headless Shell** comme moteur officiel et unique de composition des scènes graphiques et animations générées dans le logiciel. Playwright ne fait pas partie de la solution. Les points de vérité et les règles d’évolution sont dans [`memory/agents/08-remotion-hyperframes.md`](../agents/08-remotion-hyperframes.md).

## Rôle de chaque couche

1. **Composition TypeScript** : décrit les formes, textes, images, calques et animations. Son rendu reçoit un numéro de frame ou un temps explicite, donc une frame peut être calculée seule ou dans n’importe quel ordre.
2. **Canvas 2D** : dessine la frame finale à la définition et au profil colorimétrique du manifeste. Il retire le coût d’une capture PNG intermédiaire par frame.
3. **WebCodecs** : encode les images Canvas en H.264 directement depuis Chrome. Le runner journalise l’encodeur réellement sélectionné; « accélération matérielle » n’est annoncée que si le runtime l’a confirmée.
4. **FFmpeg** : assemble le flux vidéo avec l’audio AAC, puis contrôle le MP4 avec FFprobe et un décodage complet. Il ne fait pas l’encodage normal de chaque frame.
5. **Rust/Desktop** : réserve `heavy-render`, applique le budget CPU/RAM, gère la progression et l’annulation, vérifie les entrées, puis inscrit l’artefact et son reçu. Le logiciel lance le moteur localement; aucune automatisation Playwright ni service payant n’est nécessaire.

CapCut reste l’éditeur final. Les opérations de capture, de génération vocale, de montage de médias existants et de conversion ne sont pas des moteurs de composition et gardent leurs outils spécialisés.

## Pourquoi ce choix

Le pipeline dessine chaque frame dans un Canvas et la livre directement à l’encodeur vidéo. Il vise à enlever la séquence coûteuse de captures d’écran et de fichiers intermédiaires puis le passage de toutes ces images dans un second encodeur. Le calcul déterministe autorise aussi le rendu d’une frame isolée, la reprise et la mise en cache par frame.

Le résultat expérimental disponible le 8 octobre encode 1 732 frames Canvas synthétiques à 1080p30 en 17,567 s (environ 98,5 images/s), puis remuxe le flux en 0,521 s. Le rendu natif HyperFrames de référence de 57,733 s a pris 278,613 s. Ces nombres ne sont **pas** une comparaison de vitesse valide : le premier test n’a pas dessiné une composition réelle, n’a pas inclus l’audio et n’a pas confirmé le codec matériel; le second inclut le rendu réel, la capture et l’audio. Ils justifient de développer le moteur direct, pas de promettre un facteur d’accélération. L’article d’inspiration rapporte un rendu personnalisé Canvas/Chrome/WebCodecs rapide, mais précise que ses résultats dépendent d’une vidéo et d’une machine particulières : [benchmark Canvas de Codelynx](https://www.codelynx.dev/posts/benchmark-remotion-hyperframes-canvas).

## Règle de migration

- À partir de cette décision, ne pas créer de nouvelle composition HyperFrames ni ajouter de fonction de rendu au moteur legacy.
- Conserver les compositions, modèles, MP4 et reçus historiques sans modifier leur provenance. Migrer les usages actifs vers le contrat Canvas en comparant les images, la durée, la cadence, l’audio, la taille, la qualité et le temps complet.
- Jusqu’à l’intégration, les boutons et scripts existants qui appellent HyperFrames restent un chemin transitoire; ils ne prouvent pas que le logiciel utilise déjà le moteur officiel. Il faudra migrer le runner, son registre, le catalogue natif et les modèles avant de pouvoir dire que Canvas/WebCodecs est le seul moteur d’exécution.
- Vérifier la qualité et la vitesse sur un même manifeste et une même composition réelle, à réglages identiques, avec la sélection réelle de l’encodeur et la durée totale incluant l’audio. Ne pas supprimer l’ancien chemin avant la parité visuelle et sonore.
