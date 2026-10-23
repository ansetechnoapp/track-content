# Analyse de la machine et remplacement du moteur graphique

## Demande et observations

Demande utilisateur : « analyse la puissance de ma machine et trouve moi le meilleur qui remplace 'Canvas 2D' qu'on peut utiliser pour de meilleur résultat visuelle et applique le au régle ».

Les lectures CIM de la session confirment un HP ProBook 640 G5, Intel i5-8365U 4 cœurs/8 threads, 34 064 990 208 octets de RAM physique, Intel UHD Graphics 620 avec pilote 31.0.101.2140, Windows 11 Pro 10.0.26200. Environ 15 Gio de RAM étaient disponibles au premier relevé. C: avait 84 510 892 032 octets libres et F: 50 960 949 248. Le champ AdapterRAM de 1 Gio n’est pas une mesure du budget total de mémoire graphique partagée.

Le helper live a répondu `{"protocol":"track-content-desktop-live","running":false,"schema_version":1,"sessions":[]}`. Aucun navigateur externe n’a été lancé. La compatibilité effective WebGL 2 de la surface intégrée reste non observée. Aucune dépendance PixiJS n’a été trouvée dans package.json/pnpm-lock.yaml.

## Analyse et décision appliquée

Le besoin porte sur l’enrichissement visuel des compositions, avec un GPU intégré ancien et une RAM confortable. Un changement d’API ne garantit pas une meilleure direction artistique. PixiJS apporte un graphe de scène et des effets GPU utiles aux masques, déformations, particules et traitements d’image, sans imposer des scènes 3D à toutes les vidéos. Le guide officiel PixiJS 8 recommande WebGL pour la production et classe WebGPU comme expérimental au moment de cette lecture.

Le choix retenu est PixiJS 8 / WebGL 2 + WebCodecs H.264 comme cible remplaçant le dessin principal Canvas 2D. Three.js/WebGL 2 peut compléter les scènes réellement 3D. Ce classement est une appréciation de faisabilité; aucun benchmark ne prouve une supériorité mesurée sur ce poste.

L’analyse matérielle et la comparaison sourcée sont dans [le catalogue d’outils](../../OUTILS_VIDEO_OPEN_SOURCE.md#choix-du-moteur-graphique--audit-du-19-octobre-2026). La règle propriétaire est le [fichier 08](../agents/08-remotion-hyperframes.md); les index, le pointeur natif et le guide vidéo ont été alignés. L’ancienne mention Chrome Headless Shell dans le fichier 07 a été remplacée par un renvoi vers l’autorité moteur et la surface intégrée autorisée.

## Prévention et limites

La décision précise le contrat temporel déterministe, les précontrôles GPU, les exigences de netteté, les limites de filtres, la vérification de l’export audio/vidéo et la conservation des références. Elle distingue explicitement cible et exécution existante : le runner actuel reçoit un contexte Canvas 2D; les commandes, manifestes et reçus historiques ne deviennent pas compatibles PixiJS par renommage. La politique de résolution et les budgets du projet restent référencés à leurs propriétaires.

Intervention documentaire uniquement : aucun moteur installé, aucun runner migré, aucune identité de projet modifiée et aucun nouveau rendu. Aucune vitesse, mémoire sous charge ou qualité comparative mesurée. La qualification dans la WebView2 et un rendu réel avec audio restent les étapes nécessaires avant d’annoncer une migration livrée.

## Contrôles documentaires

Relecture ciblée du contrat moteur, recherche des pointeurs actifs et contrôle de whitespace Git sur les fichiers touchés. Les références historiques qui décrivent réellement Canvas 2D restent conservées. Aucun test logiciel ni calcul lourd n’est requis pour cette mise à jour de règles.
