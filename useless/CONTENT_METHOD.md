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

## Faire cohabiter plusieurs types de contenu sur une chaîne

Une chaîne ne se contredit pas parce qu’elle utilise plusieurs formats. Elle
se contredit lorsque les vidéos promettent des choses à des publics différents,
sans lien compréhensible. La cohérence se vérifie avec trois questions :

1. Est-ce que le même spectateur peut apprécier les deux contenus ?
2. Est-ce que les deux contenus renforcent la même promesse centrale ?
3. Peut-on expliquer leur lien en une phrase ?

La règle de départ est **70 % cœur, 20 % adjacent, 10 % expérimentation**.
Le format peut changer entre une vidéo longue et un Short ; le public, le ton
et l’univers doivent rester reconnaissables.

### Exemple : développement, coding et motivation

Une chaîne peut publier :

- **Cœur — vidéo longue** : construire une application, expliquer une notion
  ou montrer un projet de développement de 8 à 20 minutes ;
- **Adjacent — Short coding** : expliquer une erreur, une commande ou une
  astuce en 30 à 60 secondes ;
- **Adjacent — Short motivation** : parler de discipline, de reprise après une
  pause ou d’un bug difficile, mais toujours du point de vue d’un apprenant ou
  d’un développeur ;
- **À éviter** : des citations de motivation générales sans rapport avec
  l’apprentissage, la programmation ou la construction d’un projet.

La phrase qui relie ces formats pourrait être : **« J’aide les débutants à
apprendre le code et à terminer des projets concrets. »** La motivation sert
alors la progression en développement ; elle ne devient pas une seconde niche.

## Bibliothèque de compatibilité par chaîne

Le projet fournit une bibliothèque initiale de **60 idées YouTube**, organisée
en cinq pistes de travail : code et projets, IA pratique, technologies de
demain, projet numérique et enquête/culture. Ces pistes ne sont pas cinq
chaînes imposées : elles servent à tester la ligne éditoriale d’une chaîne,
une piste à la fois.

Chaque piste contient 12 idées : 4 contenus cœur, 4 contenus compatibles sous
condition et 4 expérimentations. La fiche de la piste affiche aussi la
promesse, le public, ce qui peut cohabiter et ce qui doit rester en dehors de
la chaîne. Une vidéo longue et un Short peuvent donc cohabiter si leur
relation avec la même promesse est évidente.

Les idées sont enregistrées par utilisateur dans `content_ideas` au premier
chargement de la Bibliothèque. Le seed est idempotent : rouvrir l’application
ne crée pas de doublons. Chaque idée peut être filtrée dans la piste choisie,
passer par les statuts « nouvelle », « à tester », « produite », « publiée » ou
« abandonnée », puis être envoyée dans le Studio pour préparer sa production.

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
