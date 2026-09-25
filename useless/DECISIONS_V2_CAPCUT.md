# Décisions v2 — automatisation CapCut locale

Date de décision : 25 août 2026

## Décisions fermes

1. La v2 utilise **CapCut Desktop comme seul éditeur cible**. Kdenlive et les
   autres éditeurs ne font pas partie du parcours v2.
2. Le produit reste local et gratuit : aucun abonnement, aucun service cloud,
   aucune carte bancaire et aucune dépendance payante.
3. Le serveur local Node.js est l’agent système autorisé à lire les fichiers de
   la machine et à modifier les brouillons CapCut. Le navigateur sert
   d’interface de contrôle.
4. La v2 doit découvrir automatiquement les brouillons CapCut sous
   `%LOCALAPPDATA%\\CapCut\\User Data\\Projects\\com.lveditor.draft`.
   L’utilisateur ne doit pas saisir un faux chemin par défaut.
5. Le brouillon est associé au rush par des preuves locales : chemin source
   présent dans le JSON CapCut, nom, durée, résolution, fréquence d’image,
   taille et empreinte quand elle est disponible.
6. Toute écriture directe dans CapCut passe par un adaptateur versionné, un
   preflight, une sauvegarde complète, un contrôle d’empreinte et une
   vérification après écriture.
7. Une version CapCut ou un schéma inconnu reste en lecture seule. Le système
   refuse d’écrire plutôt que de deviner.
8. CapCut ouvert bloque l’écriture. Le système ne tue pas un processus qui
   pourrait contenir des modifications non enregistrées.
9. L’objectif fonctionnel de la v2 est de **retirer les segments parlés et de
   décaler le reste de la timeline**, pas seulement de poser des marqueurs de
   coupe. Les pistes concernées doivent rester alignées.
10. Les timecodes de l’analyse sont ceux de la source longue. Avant le
    preflight CapCut, ils sont convertis vers la timeline avec les couples
    `source_timerange` / `target_timerange` du brouillon. Une source de 21 min
    peut donc être utilisée dans une timeline CapCut de 1 min sans faux rejet.
11. Les décisions d’analyse prudentes restent la règle : les segments ambigus
    sont conservés et toute opération doit pouvoir être restaurée.
12. L’interface doit séparer explicitement le **plan d’analyse** du **résultat
    écrit**. Après rechargement, elle restaure l’état de la dernière opération
    et affiche une preuve avant/après : brouillon ciblé, durée originale,
    durée finale, durée retirée, plages écrites et chemin de sauvegarde.
13. Le parcours par défaut est non destructif : créer une copie de travail
    avec un nouveau `draftId`, puis **séparer les pistes vidéo en trois pistes**
    (`[V1 · 01] PAROLE + HUMAIN`, `[V1 · 02] PAROLE + SANS HUMAIN`,
    `[V1 · 03] RESTE`, puis `V2`, etc.). Les pistes audio, effet et texte du
    projet original restent intactes dans la copie. La détection humaine locale
    est obligatoire lorsqu’il existe des plages parlées ; sinon l’écriture est
    bloquée pour éviter un classement faux. Sans parole confirmée, toutes les
    portions vont dans `RESTE` et les trois pistes sont tout de même créées.
14. Chaque contrôle, écriture et restauration reçoit un identifiant et est
    ajouté à un historique local append-only avec empreintes de timeline
    avant/après. Une séparation déjà présente est refusée afin d’éviter les
    duplications.
15. Toute écriture exige que l’empreinte actuelle corresponde au dernier
    preflight. Une modification externe force un nouveau contrôle ; une
    sauvegarde connue peut restaurer les miroirs de timeline.
16. Le renommage automatique du projet Studio est autorisé uniquement après
    une confirmation visible lorsque le titre canonique de la copie diffère.
    Après cette confirmation, le clonage, le preflight, l’application, la
    vérification et la liaison exacte sont automatiques. Une liaison Studio /
    CapCut reste soumise à l’unicité dans les deux sens et à l’égalité exacte
    des titres.
17. V2 intègre un module séparé de post-traitement vocal par fichier. Il
    accepte une voix générée ou une prise humaine, traite l’audio avec FFmpeg
    en local, conserve la source, affiche un avant/après et ne remplace jamais
    automatiquement la version originale.

## Architecture retenue

```text
CapCutSpeechStudio (interface)
        ↓ HTTP local 127.0.0.1:8789
speech-removal-server (orchestrateur local)
        ↓
capcut-project-service (découverte + correspondance)
        ↓
capcut_split.py + capcut_adapters.py (preflight / écriture versionnée)
        ↓
CapCut User Data / Projects / com.lveditor.draft

CapCutSpeechStudio → voice-polish-panel → speech-removal-server
                  → voice-polish-core / FFmpeg → fichier WAV propre
```

États attendus :

```text
scan → match → analyze → clone → preflight → apply → verify → link

Pour la voix off :

import → choisir le profil → traiter → écouter avant/après → télécharger
```

Après une écriture, le parcours devient :

```text
written → review → finalize (optionnel) ou restore
```

## Hors périmètre actuel

- automatiser une version CapCut non testée ;
- fermer brutalement CapCut ;
- promettre une compatibilité universelle avec le format privé CapCut ;
- supprimer une voix isolée tout en conservant automatiquement une musique
  mélangée sans traitement de séparation de sources.

## Critère de réussite v2

Après import d’un rush, la v2 trouve le bon brouillon CapCut, affiche la
correspondance, convertit les timecodes source vers la timeline, applique la
modification avec sauvegarde, confirme que les fichiers miroirs et la structure
du brouillon restent valides, et rend cette preuve visible même après un
rechargement de l’interface.
