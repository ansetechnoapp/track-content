# Direction d’intégration des outils de production audio/vidéo

Date : 16 septembre 2026 · Domaine : `/tools` / production vidéo / Audacity / CapCut

## Contexte

Audit de l’existant après la demande de recentrer le projet sur la création de
contenu vidéo et sur l’automatisation des tâches répétitives entre les outils
déjà utilisés. La priorité est de faire évoluer Track Content sans recréer
Audacity, CapCut ou un autre éditeur dans le navigateur.

## Faits observés

- `/tools` est la surface active et le centre d’orchestration. `/studio` ne doit
  pas recevoir de nouvelles fonctionnalités.
- Un projet de production est actuellement lié à un seul projet CapCut, avec
  unicité contrôlée et correspondance exacte du titre Studio/CapCut.
- Le service local `8789` orchestre déjà la synthèse TTS, le nettoyage vocal,
  plusieurs opérations CapCut, les jobs locaux et leurs audits.
- La voix générée dispose de quatre profils parallèles, d’un audit du texte
  intégral, de cues mot par mot, de téléchargements et d’une insertion dans une
  copie CapCut protégée.
- La voix enregistrée peut déjà être importée comme fichier puis traitée par
  FFmpeg : détection de ronflette, réduction modérée du bruit, clics, désesseur,
  compression et normalisation. Ce parcours ne lit toutefois pas encore un
  projet Audacity, ne produit pas trois variantes comparables et ne possède pas
  de timecodes mot par mot pour l’insertion CapCut.
- `capcut-voice-sync-service.mjs` sait créer une copie, ajouter une piste audio
  et une piste texte, inscrire le média dans les métadonnées CapCut, auditer les
  miroirs et annuler une copie incohérente. Cette base doit être réutilisée.
- Audacity est installé sur la machine : Audacity 3.7.8 via WinGet et Audacity
  4.0.0 dans `C:\Program Files\Audacity 4\bin`. Le code ne contient encore
  aucune découverte de `.aup3`, aucune passerelle locale, aucun export/import
  contrôlé et aucun suivi de piste/clip/label Audacity.
- Les mentions d’Audacity dans `motion-template-catalog.ts` décrivent une
  chaîne conceptuelle ; elles ne constituent pas une intégration opérationnelle.
- La fiche `OUTILS_VIDEO_OPEN_SOURCE.md` indique encore Audacity comme absent et
  doit être considérée comme obsolète sur ce point jusqu’à sa mise à jour.

## Décision d’architecture

La chaîne de production reste répartie entre les outils spécialisés :

```text
Audacity = enregistrement, prises, labels et conservation du projet
Track Content = orchestration locale, analyse, variantes, rapports et décisions
CapCut = montage vidéo final, raccords, textes et export de publication
```

Le navigateur ne capture pas le microphone et ne modifie jamais directement un
`.aup3`. Il pilote un agent local à commandes limitées. Le projet Audacity reste
la source des prises ; le projet CapCut reste la destination du montage ; les
sorties intermédiaires sont des WAV/FLAC contrôlés et des rapports attachés au
projet Studio.

Le « temps réel » utile signifie une synchronisation quasi immédiate après une
prise ou un export stabilisé : détection → analyse → traitement parallèle →
comparaison → validation humaine → copie CapCut. Il ne signifie pas un
traitement destructif du signal pendant l’enregistrement.

## Évolution cible, sans régression

1. Ajouter une liaison explicite Studio ↔ Audacity, avec chemin réel, nom exact,
   empreinte, version du projet, date de lecture et piste/prise sélectionnée.
2. Découvrir et sélectionner explicitement les projets `.aup3`; ne jamais prendre
   automatiquement le premier fichier trouvé.
3. Ajouter une passerelle locale Audacity limitée à `get project info`, export
   contrôlé et import d’une nouvelle piste. Le navigateur n’envoie aucune
   commande libre au pipe Audacity.
4. Exporter d’abord en WAV/FLAC vers un dossier de travail contrôlé, conserver
   le timecode de début et les labels, puis réutiliser le moteur de nettoyage
   existant.
5. Routage qualité prudent : traitement FFmpeg léger pour une prise propre,
   moteur spécialisé optionnel pour un bruit régulier ou important, sans empiler
   tous les traitements. Produire au minimum `Naturelle`, `Claire` et `Secours`,
   avec rapports avant/après et écoute comparative.
6. Pour une prise enregistrée, ajouter une transcription/cue locale uniquement
   lorsqu’elle est demandée ou nécessaire à la synchronisation. Les timecodes
   doivent être validés avant de créer une piste texte CapCut.
7. Réutiliser la copie CapCut protégée et l’insertion additive existantes. Ne
   jamais écraser les pistes existantes, ne jamais modifier l’original et refuser
   les doublons par empreinte/opération.
8. Rendre chaque audio, rapport, variante, cue et manifeste récupérable depuis
   `/tools`, avec prévisualisation, copie ou téléchargement depuis l’interface.
9. Conserver les états et l’historique par `projectId`; Redux ne garde que les
   métadonnées sérialisables, jamais les fichiers, blobs, objets Audacity ou
   références de lecteurs.

## Garde-fous obligatoires

- Refuser un projet Audacity déplacé, modifié depuis la dernière lecture ou
  verrouillé de manière incompatible, jusqu’à une sélection/confirmation
  explicite.
- Refuser une piste absente, un export vide, une durée incohérente ou un
  timecode dépassant la timeline CapCut.
- Créer une sauvegarde avant import dans Audacity et une copie avant écriture
  CapCut.
- Utiliser des chemins contrôlés sous `work/audacity/` et un jeton local à durée
  limitée si un pipe expérimental est utilisé.
- Coordonner les jobs par `operationId`, empreinte et verrou; rendre les reprises
  idempotentes et supprimer les sorties partielles en cas d’échec.
- L’écoute et la validation humaine restent obligatoires : l’automatisation
  prépare et compare, elle ne choisit pas silencieusement une prise ou un
  traitement créatif.

## Validation de cet audit

- `pnpm typecheck` : réussi.
- Contrats ciblés voix/CapCut/outils : 39/39 réussis.
- Vérification locale : `ffmpeg`, `ffprobe`, Audacity 3.7.8 et Audacity 4.0.0
  sont disponibles ; aucun `.aup3` n’a été trouvé dans le dépôt.

## Limites actuelles

La passerelle Audacity, la sélection de pistes/labels, les variantes enregistrées
et la transcription des prises importées restent à construire. Cette note fixe
la direction afin que leur implémentation prolonge les services existants au lieu
de créer un second éditeur ou un second système de persistance.
