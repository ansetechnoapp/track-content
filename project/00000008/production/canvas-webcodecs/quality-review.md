# Revue qualité — aperçu de travail du 9 octobre 2026

## Statut

La première réalisation reste rejetée à **5/20**. Le dernier aperçu est une reprise de travail **non validée**, pas un livrable. `users.md` reste la grille de finition de référence. Cette composition est dessinée et animée en Canvas 2D puis encodée avec WebCodecs; aucune image générée directement ni capture de la source n’y est utilisée. La règle des douze images par scène appartient au flux image-vers-vidéo (notamment Google Flow) et ne s’applique pas à cette animation codée.

## Aperçu et provenance

- MP4 courant : `renders/b8fd25b6-f157-40b8-8710-3831fdea0ac9-preview.mp4`
- Rapport : `C:/Users/kevin/.track-content/TrackContent/Desktop/artifacts/canvas-webcodecs/c665cc65f2735d4cc0d2ed0a/b8fd25b6-f157-40b8-8710-3831fdea0ac9-preview.json`
- Run : `agent-run-7df460be-a7c6-4a1b-b6aa-9aabefc15545`; composition SHA-256 `93c1855a0ca849fe57d5a79d281719f65c746b22407de0f4ff3221ba241c3b0b`.
- Source : `A calm product promo animation for Claude- a Fable 5.5 video.mp4`; SHA-256 `f592a8c7fd49524d796268bc04294e71b22eac0ffb258e7fe452814cc0369f6e`.
- Sortie : 1280 × 720, 30 i/s, 1 732 images, 57,733 s; H.264 High, BT.709 limité. Taille 10 302 383 octets; SHA-256 `9351a8b71aa49229de4b36b4c72bdfd142bc6ec1c5c156920affd5c718a41064`.
- Audio : le rapport confirme la copie sans réencodage de l’AAC stéréo 48 kHz de la source. Aucun contrôle d’écoute, de synchronisation musicale ou de qualité perçue n’a été fait.

## Corrections déjà rendues dans cet aperçu

- Les signes d’interface, le pointeur, les coches, les flèches, le pictogramme Claude et les icônes sont tracés en Canvas au lieu d’être remplacés par des glyphes d’icône.
- Le fond ivoire a un dégradé radial et un dither déterministe; les surfaces flottantes reçoivent une ombre et un reflet léger.
- Les scènes ont des micro-animations codées : curseurs, point du graphique, cartes, réseau, barres vocales, points de chargement, sélection et caret.
- Le personnage pixel a été redessiné aux proportions mesurées : tête plus haute, bras latéraux plus courts, pieds moins longs, bords francs et centre vertical réaligné. Les frames 726 et 1284 montrent une silhouette et un placement plus proches de la référence; de petits écarts persistent.
- Le graphique a été recalé sur les frames 285, 300 et 330 : carte plus haute, séquence des barres ajustée, axes et cinq repères circulaires. Le second slogan de fin a été éclairci pendant son fondu.
- Les informations lisibles reprises de la source sont cohérentes avec le sujet : `Fable 5.5`, `Claude Code v2.1.289`, `~/acme/checkout`, `45 passed`, et les totaux du tableur 6 247, 6 661, 7 415 et 8 157.
- Le raccord pixel → 3D vers 24,33 s a été recadré aux indices de frame de la source. Dans v8, le raccord autour de 43 s et le tour principal de la mascotte ont été resynchronisés; les images b8fd montrent toutefois que l’entrée 3D est encore trop précoce vers 42,9 s.
- Après comparaison à temps appariés, la mascotte 3D revient à l’illustration pixel vers 44,1 s puis disparaît avant le carré orange vers 44,5 s. Le fantôme superposé à 44,5 s a disparu; la taille du carré reste inférieure à celle de la source.
- Le fondu de sortie prématuré du mot-symbole a été retiré : la marque reste visible jusqu’à la dernière image.

## Comparaisons effectuées

Les planches v8 alignent les images par **indice de frame décodée**; les premiers essais fondés sur les PTS étaient décalés et ne servent pas de preuve. Elles ne décrivent pas à elles seules le rendu b8fd, qui a reçu une nouvelle correction autour de 42,9–44,5 s.

- 24,2–26,1 s : 20 paires à 10 i/s.
- 42,2–45,4 s : 33 paires à 10 i/s sur v8; cette plage ne valide pas le nouveau raccord b8fd autour de 42,9–44,5 s.
- Inspection de frames exactes à 9,5, 10,0, 11,0, 24,2, 42,8 et 54,0 s.
- Zoom du bloc de fin de 47,7 à 57,7 s sur v8 : recadrage 896 × 600, 21 paires à 2 i/s. Cette passe confirmait que la marque restait visible jusqu’à la dernière frame; cette zone n’a pas changé dans b8fd, mais la planche n’a pas été régénérée depuis ce fichier.
- Pour le rendu b8fd, sept images appariées par recherche temporelle ont été inspectées à 42,90, 43,20, 43,60, 44,00, 44,10, 44,30 et 44,50 s (`v9-mascot-42_90.png` à `v9-mascot-44_50.png`). C’est une vérification ciblée, pas une passe dense complète à 10 i/s; l’alignement de ces sept images n’est pas présenté comme une preuve par indice décodé.

Les planches v8 sont dans `review-evidence/2026-10-09/` : `current-v8-mascot-turn-42.2-45.4s-10fps-page-01.png` et `-page-02.png`, les `current-v8-closing-zoom-47.7-57.7s-2fps-page-*.png` et les pages `current-v8-coverage-1fps-page-*.png`. Frames exactes antérieures : `frame-0726-source-output-current.png`, `frame-1284-source-output-current.png`, `current-frame-0285-source-output.png`, `current-frame-0300-source-output.png`, `current-frame-0330-source-output.png` et `current-frame-1620-source-output.png`. La série v9 ciblée ne remplace aucune de ces passes complètes.

## Écarts visuels encore visibles

- **Mascotte 3D :** à 42,90 s, la sortie montre déjà une forme 3D/translucide alors que la source est encore pixel; l’entrée volumétrique est trop précoce et produit un fantôme. La silhouette, les proportions, les pattes, la perspective, le modelé et la rotation restent différents. À 24–26 s et autour de 43 s, le volume n’est pas encore fidèle.
- **Transition vers le carré :** le chevauchement de la mascotte a disparu sur l’échantillon à 44,50 s, mais le carré orange rendu est plus petit que celui de la source.
- **Interfaces :** navigateur, tableur, terminal, chat, diapositive et sélecteur restent des reconstructions simplifiées. Leur contenu principal est cohérent, mais plusieurs espacements, textes fins, tailles et détails de chrome ne correspondent pas à la source.
- **Système graphique :** le dither, les ombres et les tracés d’icônes corrigent des défauts précis; une vérification de l’ensemble de la composition reste nécessaire pour confirmer une rampe commune de rayons, traits, espacements, tailles et opacités.
- **Transitions :** les raccords de mascotte ont été corrigés localement. Plusieurs autres changements de plan s’appuient toujours sur un fondu vers le fond; leur chorégraphie objet-à-objet n’a pas été revue sur toute la durée.
- **Typographie et logo :** les polices disponibles donnent une approximation visuelle; la correspondance des formes de lettres, du centrage optique et des espacements fins avec la source n’est pas certifiée.

## Maintiens et mouvement

Le code identifie les porteurs de mouvement suivants. Cette liste est une lecture du code, pas une validation image par image de la sortie en lecture continue.

| Plage indicative | Porteurs d’attention prévus par le code |
|---|---|
| 0–9,35 s | curseur de saisie, rayon Claude, texte révélé et lignes qui apparaissent en cascade |
| 9,38–17,78 s | point du graphique, cartes, caret, réseau, onde, respiration du téléphone, points de chargement |
| 17,72–27,78 s | caret et éléments du terminal, apparition de la coche, évolution de la mascotte, pointeur et étiquette |
| 27,68–39,2 s | éléments du navigateur, déplacement du pointeur, sélection de feuille et de diapositive, saisie du chat, caret JSON, réseau et choix du modèle |
| 39,12–47,86 s | révélation des pictogrammes, déplacement de la grille, rotation de la mascotte et rayons colorés |
| 47,96–57,733 s | slogans qui apparaissent et se chevauchent, légère respiration du mot-symbole |

Les anciennes planches contiennent des images fixes extraites de maintiens; elles ne remplacent pas le contrôle des plans figés dans la version courante. Il reste à établir, sur la durée entière, qu’un seul porteur lisible garde l’attention sans mouvements concurrents.

## Contrôles non effectués et décision

- La sortie b8fd n’a pas de comparaison complète propre à elle sur 57,733 s. Les planches v8 ne valent pas preuve pour la zone modifiée; sept images seulement ont été inspectées dans cette zone.
- La lecture muette continue de la sortie n’a pas été faite.
- La source et la sortie n’ont pas été écoutées. L’égalité binaire des pistes ne permet pas de juger les appuis, le mixage ou la synchronisation.
- Les maintiens n’ont pas tous été examinés frame par frame; les mouvements listés ci-dessus sont déduits du code.
- L’audit `pnpm run project:registry-audit` a déjà signalé que l’inventaire CapCut n’a pas pu être vérifié et qu’il ne reconnaît pas les libellés `Titre` et `Identifiant Studio` d’`Info.md` comme `title` et `projectId`. Les valeurs d’identité n’ont pas été modifiées.

En conséquence, garder le statut **aperçu de reprise non validé**. Pas de rendu final, pas de nouvel import CapCut et pas de déclaration de clôture avant correction des écarts visuels, comparaison complète et relectures continues muette et sonore.
