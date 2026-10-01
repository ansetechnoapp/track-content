**Ce fichier contient des remarques très importantes pour vous aider à mieux réaliser le montage vidéo de ce projet, mais aussi d'autres projets à l'avenir.Lorsqu'on travaille, il est toujours important de penser à l'avenir, plus précisément à la manière de faciliter la tâche des futurs agents (LLM) qui travailleront sur des projets futurs suivant la même logique, ou qui pourront s'en inspirer. C'est pourquoi il est important de connaître le type de contenu vidéo d'un projet, ce qui s'avère très utile.**

::::::::::::::::::::::::::::::::::::::::::
:::::::::::::::::::::ce 01/10/2026 — 00:46

## Contexte du projet

- Pour présenter ce type de montage vidéo à un agent, il faut d'abord lui fournir le contexte : l'élément sur lequel il doit se baser pour comprendre ce qu'il faut faire.
- Point de départ de ce projet : **un audio** à la timeline. Attention : ce n'est pas encore un fait vérifié. Il faut d'abord inspecter **toutes les pistes** du brouillon CapCut pour confirmer la liste réelle des éléments présents (audio, vidéo, texte, légendes…) ; d'autres éléments peuvent exister.
- Objectif du projet : réaliser l'audio, puis les visuels à partir de cet audio.

## Chaîne de raisonnement attendue (étape par étape)

L'agent doit dérouler cette logique dans l'ordre, sans sauter d'étape :

0. **Vérification préalable des pistes.** Avant tout raisonnement, lister toutes les pistes de la timeline du projet CapCut et constater ce qui existe réellement. La chaîne ci-dessous part de l'hypothèse « un audio » ; si l'audit révèle d'autres éléments (textes, légendes, vidéos), les intégrer au plan au lieu de les recréer.
1. **Audio → Texte.** Puisque l'élément de base est un audio, en déduire qu'il faut des légendes ou des textes liés à cet audio (sauf si l'audit de l'étape 0 montre qu'ils existent déjà). Transcrire l'audio et vérifier de quoi il parle pour obtenir un texte exploitable.
2. **Texte → Idées visuelles.** À partir de ce texte, imaginer ce qui peut illustrer chaque passage.
3. **Bibliothèque CapCut d'abord.** Avant même de penser à générer des images, consulter la bibliothèque native de CapCut : certains éléments existants (titres, formes, stickers) peuvent déjà servir d'illustration.
4. **Décision par idée.** Pour chaque idée, trancher : un élément CapCut suffit-il ? Faut-il une illustration ? Faut-il générer des images ?
5. **Ordonnancement.** Organiser ensuite toutes ces idées en une suite cohérente pour le montage.

## Exigence spécifique à ce projet

- Le montage doit être **animé grâce au code, puis converti en vidéo** (montage programmatique, pas un assemblage manuel).
- Une image explicative sera ajoutée dans `C:\Users\kevin\Allproject\track_content\project\00000001\img` : elle servira de référence pour comprendre le résultat attendu.


:::::::::::::::::::::
::::::::::::::::::::::::::::::::::::::::::