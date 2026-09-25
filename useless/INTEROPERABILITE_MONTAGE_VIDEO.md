# Interopérabilité entre Track / Content et un logiciel de montage

> Note de décision et de recherche — mise à jour le 23 août 2026

## Objectif

Track / Content prépare le contenu : angle original, script, storyboard,
assets, sous-titres et décisions de montage. Un logiciel de montage vidéo doit
ensuite permettre de reprendre ces éléments dans une vraie timeline pour
continuer les modifications sans tout reconstruire.

Le besoin important n’est donc pas seulement d’exporter un MP4. Il faut
exporter une **timeline éditable**.

## État actuel du projet

Le Studio général exporte actuellement :

- un brief Markdown (`.md`) ;
- un manifeste JSON (`.json`) ;
- un storyboard CSV (`storyboard.csv`) lorsque le manifeste est préparé avec
  `pnpm run studio:prepare` ;
- les médias et rendus locaux séparément.

Le **Nettoyeur de paroles** produit désormais, après validation manuelle, un
fichier `output/timeline.otio` importable dans Kdenlive et un pack
`output/handoff.zip` pour les autres éditeurs. La timeline contient
trois groupes alignés sur le timecode de la source :

1. la version complète segmentée ;
2. les passages parlés proposés à la suppression ;
3. les passages sans parole à conserver.

Chaque groupe possède une piste vidéo et, si la source en contient une, une
piste audio. Les espaces vides servent à conserver l’alignement avec la vidéo
originale ; il suffit ensuite d’activer le groupe voulu dans Kdenlive pour
continuer le montage ou préparer un export. Le nettoyeur conserve aussi
`output/decisions.json` et `output/manifest.json` dans le projet local. Le
fichier OTIO référence le média source stable du projet au lieu de dupliquer
la vidéo. Le pack ajoute `output/handoff/timeline.otio` avec des références
relatives, `timeline.otioz` avec le média inclus, `preview.mp4`,
`subtitles.srt`, `manifest.json`, `decisions.json` et un README. Le MP4 est un
aperçu des passages conservés, pas le master final. L’export OTIO du Studio
général, avec storyboard et plusieurs assets, reste une étape distincte.

## Format recommandé : OpenTimelineIO

**OpenTimelineIO (`.otio`)** est le format d’échange à viser. Il peut décrire
les clips, les pistes, les positions dans le temps, les transitions simples,
les marqueurs et les métadonnées. Il ne contient généralement pas les vidéos
et les audios eux-mêmes : il référence des fichiers externes.

Le pack recommandé est donc :

```text
projet-montage/
├── timeline-kdenlive.otio
├── timeline.otio
├── timeline.otioz
├── preview.mp4
├── subtitles.srt
├── manifest.json
├── decisions.json
├── media/source.mp4
└── README.md
```

Pour DaVinci Resolve, `timeline.otioz` regroupe maintenant la timeline et le
média source dans la structure OTIOZ 1.0.0. Pour un échange entre plusieurs
logiciels, `timeline.otio` avec le dossier `media/` conservé à côté reste le
format principal. Le pack `.zip` regroupe les deux profils.

## Comparaison des options

### 1. Kdenlive — meilleur choix sur l’ordinateur actuel

**Profil :** gratuit, open source, local, Windows, montage multipiste et
vertical.

**Interopérabilité :** import et export OpenTimelineIO. Les proxys permettent
de monter avec des versions allégées des rushs, puis de rendre avec les
originaux.

**Pourquoi le choisir :**

- respecte le budget de 0 € du projet ;
- les exigences officielles pour la HD correspondent à la machine : quatre
  cœurs et 8 Go de RAM minimum, alors que la machine possède 32 Go ;
- adapté aux vidéos 1080p verticales, aux textes, à la musique et aux
  sous-titres ;
- fonctionne sans abonnement obligatoire.

**Limites :** les effets, titres complexes, plugins et réglages propriétaires
ne se transfèrent pas toujours par OTIO. Il faut utiliser Kdenlive comme
logiciel principal de montage si l’on veut rester léger et local.

**Recommandation :** option principale maintenant, avec proxys activés et
aperçu réduit.

### 2. CapCut Desktop — meilleur confort pour les Shorts, mais pas pour le
transfert de projet

**Profil :** très pratique pour les vidéos TikTok, Shorts, les textes animés,
les effets et les modèles sociaux. La version installée fonctionne sur la
machine du projet.

**Interopérabilité :** CapCut ne prend pas directement en charge l’import ou
l’export des fichiers de projet d’autres logiciels. Le passage par un MP4
aplatit la timeline ; les pistes, effets et calques ne restent plus séparés.
Les fichiers SRT peuvent toutefois être importés sur Desktop.

**Pourquoi le choisir :** montage social rapide et interface facile.

**Limites :** format de projet propriétaire, pas de support OTIO documenté,
fonctionnalités et éléments marqués Pro susceptibles de nécessiter un compte
ou un paiement, offres variables selon le pays et la version.

**Recommandation :** bon outil de finition rapide, mais ne pas le choisir
comme cible principale de l’export éditable de Track / Content.

### 3. DaVinci Resolve Studio — meilleur choix professionnel futur

**Profil :** montage, étalonnage, effets Fusion et audio Fairlight dans le
même logiciel.

**Interopérabilité :** import/export OTIO et OTIOZ, ainsi que des échanges
professionnels par AAF, XML et EDL. Le format OTIOZ peut emporter les médias
avec la timeline.

**Pourquoi le choisir :**

- cadre de travail professionnel très complet ;
- excellent pour évoluer vers des montages plus complexes ;
- bonne continuité entre montage, couleur, effets et audio ;
- pas besoin de reconstruire la timeline si Track / Content produit un OTIO
  propre.

**Limites sur la machine actuelle :** les versions récentes de Resolve
demandent une mémoire vidéo nettement supérieure à celle disponible sur
l’Intel UHD 620. Les proxies ne corrigent pas entièrement une carte graphique
trop limitée pour l’interface, les effets et Fusion.

**Recommandation :** premier choix si une future machine possède une carte
graphique dédiée adaptée. Ne pas acheter ou installer ce logiciel comme
solution immédiate pour le HP ProBook.

### 4. Adobe Premiere Pro — meilleur écosystème professionnel

**Profil :** logiciel professionnel très répandu, avec un écosystème autour
d’After Effects, Audition, Media Encoder et des outils de collaboration.

**Interopérabilité :** depuis la version 26.3, Premiere prend en charge
l’import et l’export OTIO. Il prend aussi en charge AAF, EDL et XML pour les
échanges avec d’autres environnements de postproduction.

**Pourquoi le choisir :**

- compatibilité large avec les studios, agences et prestataires ;
- beaucoup de formations, plugins et workflows professionnels ;
- bon choix si le projet doit être repris par d’autres monteurs.

**Limites sur la machine actuelle :** Adobe demande actuellement au moins
4 Go de mémoire vidéo pour Windows dans les exigences de Premiere. L’Intel
UHD 620 du HP ProBook ne correspond pas à cette configuration. Premiere
nécessite également un Adobe ID et une connexion pour l’activation et
l’utilisation.

**Recommandation :** choix futur si l’objectif devient la compatibilité avec
des professionnels utilisant Adobe et si la machine est remplacée. Pas le
meilleur choix pour le HP ProBook actuel.

### 5. Avid Media Composer — option broadcast, trop spécialisée ici

**Profil :** montage professionnel pour télévision, cinéma, news et grosses
équipes.

**Interopérabilité :** les versions récentes prennent en charge l’import
OTIO ; AAF reste également un format central dans les workflows Avid.

**Pourquoi l’envisager :** organisation solide des médias, montage précis et
bonne place dans les chaînes de postproduction professionnelles.

**Limites :** interface et méthode de travail plus complexes, surdimensionnées
pour des Shorts et des vidéos verticales simples. Avid recommande des systèmes
qualifiés ; la compatibilité exacte avec l’i5 et l’Intel UHD 620 n’est pas
garantie.

**Recommandation :** ne pas le retenir pour ce projet sauf si un futur travail
avec une chaîne de télévision ou une équipe Avid le justifie.

### 6. VEGAS Pro, Lightworks et autres solutions payantes

Ces logiciels peuvent être intéressants comme monteurs, mais aucune prise en
charge OTIO officielle et suffisamment claire n’a été retenue dans cette
étude. Ils peuvent parfois échanger par EDL, XML ou AAF, mais cela ne garantit
pas un aller-retour propre avec la timeline de Track / Content.

**Recommandation :** ne pas construire l’intégration du projet autour d’eux
sans test concret d’import, de relink des médias et de réexport.

## Décision selon le scénario

| Situation | Choix recommandé | Format |
|---|---|---|
| Montage immédiat sur le HP ProBook | Kdenlive | `.otio` |
| Shorts très rapides avec modèles et effets sociaux | CapCut | médias + `.srt`, pas de round-trip fiable |
| Futur PC avec carte graphique dédiée et outil complet | DaVinci Resolve Studio | `.otio` ou `.otioz` |
| Travail avec agences et monteurs Adobe | Premiere Pro 26.3+ | `.otio`, AAF, XML ou EDL |
| Production broadcast avec équipe Avid | Media Composer | `.otio` ou AAF |

## Workflow d’intégration à développer

1. Le Studio produit le manifeste, le script et le storyboard.
2. L’utilisateur associe chaque scène à un asset local autorisé.
3. Track / Content génère les pistes vidéo, audio, marqueurs et timecodes.
4. Le Nettoyeur de paroles exporte le pack `.zip` avec `timeline-kdenlive.otio`, la timeline portable OTIO/OTIOZ, le média, l’aperçu MP4, le SRT, les décisions et le manifeste ; le Studio général pourra reprendre le même contrat pour ses assets.
5. Kdenlive importe `timeline-kdenlive.otio` ; Resolve, Premiere Pro 26.3+ ou Avid Media Composer 2025.6+ essaient `timeline.otioz` puis `timeline.otio` ; un éditeur léger utilise `preview.mp4` et `subtitles.srt`.
6. L’utilisateur ajoute les effets propres au logiciel, les titres finaux et
   les réglages de publication.
7. Le logiciel exporte le MP4 final vertical 1080×1920 ; `preview.mp4` n’est pas considéré comme le master.
8. Une future fonction pourra réimporter l’OTIO pour récupérer les nouvelles
   décisions de coupe, mais pas nécessairement les effets propriétaires.

## Règles techniques pour un transfert fiable

- conserver les médias dans un dossier stable et éviter de les déplacer ;
- utiliser des noms de fichiers simples sans accents ni caractères spéciaux ;
- enregistrer la résolution, la fréquence d’image et le timecode dans le
  manifeste ;
- partir sur 1080×1920, 30 fps pour les Shorts du projet ;
- exporter les sous-titres séparément en `.srt` ;
- utiliser OTIO pour les coupes, pistes, marqueurs et timecodes ;
- recréer dans le logiciel final les effets et titres qui n’ont pas d’équivalent
  d’échange ;
- conserver toujours le manifeste JSON original et une copie du pack exporté ;
- ne jamais utiliser une vidéo de référence tierce comme asset sans droits.

## Conclusion

Le format commun à développer est **OpenTimelineIO**.

La recommandation pratique est :

- **Kdenlive maintenant** sur le HP ProBook ;
- **DaVinci Resolve Studio plus tard** si la machine reçoit une carte graphique
  dédiée ;
- **Premiere Pro** seulement si l’objectif devient la compatibilité avec un
  écosystème professionnel Adobe ;
- **CapCut** pour la rapidité sociale, mais pas comme destination d’un
  transfert de timeline éditable.

## Sources officielles consultées

- [OpenTimelineIO — documentation](https://opentimelineio.readthedocs.io/en/latest/)
- [Kdenlive — configuration et OTIO](https://docs.kdenlive.org/en/user_interface/menu/file_menu.html)
- [Kdenlive — exigences système](https://docs.kdenlive.org/en/getting_started/installation.html)
- [Kdenlive — proxys](https://docs.kdenlive.org/en/project_and_asset_management/project_settings/proxy_settings.html)
- [DaVinci Resolve — OTIO et OTIOZ](https://documents.blackmagicdesign.com/SupportNotes/DaVinci_Resolve_18.5_New_Features_Guide.pdf)
- [Adobe Premiere — notes de version et OTIO](https://helpx.adobe.com/premiere/desktop/whats-new/release-notes.html)
- [Adobe Premiere — exigences système](https://helpx.adobe.com/premiere/desktop/get-started/technical-requirements/adobe-premiere-pro-technical-requirements.html)
- [Avid Media Composer — nouveautés 2025.6](https://resources.avid.com/SupportFiles/attach/Media_Composer/Media_Composer_v2025.6_What%27s_New.pdf)
- [CapCut — transfert de projets tiers](https://www.capcut.com/help/how-to-export-pro-project)
