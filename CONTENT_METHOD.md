# Méthode de production Track / Content

## But

Construire un système local et gratuit pour transformer une référence éditoriale
en contenu original, vérifié et publiable. Une référence sert à comprendre un
sujet, une structure ou une question ; elle ne devient pas automatiquement un
asset à télécharger ou à republier.

## Pipeline de production

```text
Référence publique
  -> fiche source et droits
  -> angle original
  -> faits vérifiés
  -> assets détenus/licenciés/créés
  -> script et storyboard
  -> voix, montage et sous-titres locaux
  -> contrôle humain
  -> export manuel
```

## Ce qui peut être automatisé

- lecture des métadonnées publiques et normalisation des URL ;
- extraction de thèmes et proposition d’angles ;
- création d’un brief, d’un script de travail et d’un storyboard ;
- génération de checklists, timecodes et dossiers de production ;
- préparation des variantes verticales et des sous-titres après validation.

## Ce qui doit rester une validation humaine

- autorisation ou licence de chaque asset tiers ;
- vérification des chiffres, noms, citations et promesses ;
- choix final de l’angle et réécriture ;
- contrôle de la voix, de la musique, des logos et des attributions ;
- relecture avant export et publication.

## Règles de sécurité éditoriale

1. « Trouvé sur Internet » ne signifie pas « libre de réutilisation ».
2. Ne pas supprimer un filigrane, un logo ou une attribution.
3. Ne pas reprendre le script, la voix, la musique ou le montage d’une source.
4. Remplacer les images tierces par des assets autorisés ou créés localement.
5. Conserver la preuve de licence dans le dossier du projet.
6. Ne pas automatiser la publication tant que les contrôles ne sont pas validés.

## Stack à 0 €

Le Studio reste indépendant d’une API payante. Pour la production locale,
privilégier les outils recensés dans `OUTILS_VIDEO_OPEN_SOURCE.md`, notamment
Kdenlive, FFmpeg, Audacity, whisper.cpp, Subtitle Edit, GIMP et ImageMagick.
