# Automatisation sûre de timeline CapCut

> **Politique v2 :** CapCut Desktop est l’éditeur cible unique. La v2 doit
> découvrir les brouillons localement et piloter le preflight et l’écriture
> depuis l’agent local ; elle ne doit pas déléguer le montage à Kdenlive.
> Les décisions durables sont conservées dans
> [`DECISIONS_V2_CAPCUT.md`](./DECISIONS_V2_CAPCUT.md).

Le dépannage reproductible du comparatif A/B est conservé dans
[`memory/index.md`](./memory/index.md), avec le compte rendu détaillé du jour :
[`memory/2026-09-03/01-capcut-comparatif.md`](./memory/2026-09-03/01-capcut-comparatif.md).
Il couvre les tailles `0.0B`, les chemins longs, l’index Windows, l’identifiant
de timeline, les doublons et les miniatures.

Le script `tools/capcut_split.py` modifie les brouillons locaux de CapCut
Desktop afin que les séparations apparaissent dans la timeline à la prochaine
ouverture du projet.

## Profil du montage de référence « Comparatif constructions A ou B »

La dernière référence observée dans CapCut est verticale en 1080×1920, 9:16,
30 fps et dure 61 s. Les 5 premières secondes restent réservées au texte
d’introduction. Ensuite, le montage vidéo alterne un bloc de 3 s en vue
partagée, un bloc de 3 s sur A en plein écran, un bloc de 3 s en vue partagée,
puis un bloc de 3 s sur B en plein écran. Ce cycle recommence jusqu’à 53 s.
Pour conserver cette accroche sans cacher une vidéo, la piste vidéo basse doit
rester réellement vide de 0 à 5 s ; A et B sont placées sur les deux pistes
supérieures. Un clip transparent, muet ou masqué n’est pas un espaceur valide.

| Temps | Composition CapCut | Chronologie source |
|---|---|---|
| 0–5 s | Texte seul | Accroche |
| 5–8 s | A en haut / B en bas | A 0–3 s, B 0–3 s |
| 8–11 s | A plein écran | A 3–6 s, B avance 3–6 s |
| 11–14 s | A en haut / B en bas | A 6–9 s, B 6–9 s |
| 14–17 s | B plein écran | A avance 9–12 s, B 9–12 s |
| … | Même cycle toutes les 3 s | A et B avancent ensemble |
| 50–53 s | B plein écran | A 45–48 s, B 45–48 s |
| 53–57 s | Texte seul | Révélation de l’estimation |
| 57–61 s | Texte seul | Appel à l’action |

Sur les plans partagés, les deux vidéos occupent chacune environ 1080×960 :
la mise à l’échelle CapCut est proche de `x=1, y=0,5`, avec A translatée vers
le haut et B vers le bas. Les vidéos sources restent muettes ; une voix off ou
une musique autorisée est une piste séparée et facultative. Le comparateur web
reprend ce rythme dans sa timeline et son aperçu avant de créer le brouillon
local.

Il ne nécessite aucun abonnement, aucun service en ligne et aucun paquet Python
externe.

## Comparatif A/B : création automatique d’un nouveau brouillon

L’outil `Comparateur de deux constructions` appelle le service local et utilise
`tools/capcut-comparison-service.mjs`. Le bouton **Créer et ouvrir dans CapCut**

- contrôle les deux fichiers MP4 avec FFmpeg local ;
- choisit un brouillon CapCut vertical 1080×1920 / 30 fps avec deux pistes comme modèle ;
- crée un nouveau dossier de projet sans modifier les brouillons existants ;
- libère la piste vidéo basse de 0 à 5 s, puis place A et B sur les pistes supérieures ;
- place A en haut et B en bas sur les plans `split`, puis passe chaque source en plein écran quand la timeline le demande ;
- coupe l’audio original et ajoute l’accroche, la révélation et le CTA comme textes CapCut ;
- met à jour les miroirs de timeline et l’index `root_meta_info.json` ;
- ouvre CapCut après la génération, si CapCut était fermé.

CapCut doit être fermé pendant l’écriture. La voix off et la musique restent à
ajouter dans CapCut tant que leurs fichiers autorisés ne sont pas fournis à
l’interface. Si aucun modèle vertical à deux pistes n’est détecté, il faut en
créer un seul manuellement ; les générations suivantes sont ensuite
automatiques.

## Périmètre actuel

- Windows et CapCut international (`app_source: cc`) ;
- registre d’adaptateurs versionnés, avec un adaptateur d’écriture limité à CapCut 9.2.x et au schéma `360000` ;
- séparation de segments vidéo à des positions données ;
- retrait de plages parlées avec décalage de la timeline (`remove-ripple`) ;
- séparation optionnelle en trois pistes CapCut (`separate`), sans réduire la
  durée du projet : `PAROLE DÉTECTÉE + HUMAIN VISIBLE`, `PAROLE DÉTECTÉE + NON
  HUMAIN VISIBLE` et `RESTE` ;
- conversion des timecodes source vers les timecodes CapCut à partir de
  `source_timerange` et `target_timerange` ;
- plusieurs positions possibles en une exécution ;
- synchronisation des copies de timeline détectées, y compris les miroirs
  imbriqués de CapCut 9.2 ;
- sauvegarde complète du dossier avant écriture ;
- simulation par défaut ;
- copie de travail automatique du brouillon sélectionné avant toute écriture ;
- contrôle préliminaire explicite avant chaque écriture ;
- relecture des empreintes juste avant chaque remplacement de fichier ;
- refus si CapCut est encore ouvert, si les miroirs divergent ou si la version
  n’est pas couverte.
- historique local append-only des contrôles, écritures et restaurations,
  avec identifiant d’opération et empreintes de timeline avant/après ;
- refus d’une seconde séparation sur un projet qui contient déjà des pistes
  catégorisées, y compris les anciennes pistes `À CONSERVER` / `À SUPPRIMER` ;
- restauration vérifiée depuis une sauvegarde connue du projet.

L’opération `remove-ripple` retire des plages et décale les segments suivants
sur un brouillon qui ne contient que des pistes vidéo. Si des pistes audio,
effet ou texte contiennent des segments, la découpe directe est refusée pour
éviter un décalage silencieux ; le parcours automatique utilise alors la
séparation sur copie de travail.

L’opération `separate` conserve la durée originale et duplique chaque piste
vidéo en trois pistes nommées `[V1 · 01] PAROLE + HUMAIN`,
`[V1 · 02] PAROLE + SANS HUMAIN` et `[V1 · 03] RESTE` (puis `V2`, etc.). Les
plages parlées sont
classées avec la détection humaine locale ; les portions sans parole confirmée
et les portions visuelles non classées vont dans `RESTE`. Si aucune parole
n’est confirmée, aucune classification humaine n’est nécessaire : tous les
segments vont dans `RESTE`, et les trois pistes sont quand même créées. Les segments gardent
leurs positions d’origine afin de permettre une vérification dans CapCut.
Si des plages parlées existent mais que la détection humaine locale n’est pas
disponible, le mode trois pistes est refusé pour éviter une classification
inventée. Les pistes audio, effet et
texte existantes restent inchangées dans le plan ; seule la structure des
pistes vidéo est partitionnée.

Le bouton d’automatisation crée une copie complète du projet CapCut sélectionné,
avec un nouveau `draftId`, puis propose un titre canonique comme
`Nom original · Copie Paroles & humains`. Après la confirmation unique du
renommage Studio, l’analyse, le preflight, la sauvegarde et l’écriture sont
enchaînés sur la copie. Le projet original et son `draftId` ne sont jamais
écrits par ce parcours.

L’application ne réutilise pas un ancien contrôle pour écrire. L’écriture
exige le dernier identifiant de prévalidation, compare son empreinte avec une
nouvelle lecture de la timeline, puis relance encore le contrôle dans
l’adaptateur. Une modification manuelle faite dans CapCut entre deux étapes
est signalée ou bloque l’écriture. L’historique est conservé dans le projet
local, même lorsque l’affichage courant est réinitialisé pour choisir un autre
mode.

```powershell
python .\tools\capcut_split.py separate "C:\chemin\vers\mon-projet" --segments 5-10,20-25 --categories '[{"start":5,"end":10,"category":"speech-human"},{"start":20,"end":25,"category":"speech-non-human"}]'
```

L’interface transmet automatiquement ces catégories après l’analyse audio et
visuelle. Le script direct exige aussi `--categories` pour conserver cette
classification explicite ; les plages non listées sont placées dans `RESTE`.
Si aucune parole n’est confirmée, utilisez `[]`.

## Inspecter un projet

```powershell
python .\tools\capcut_split.py inspect "C:\chemin\vers\mon-projet"
```

Pour obtenir un rapport exploitable par un autre script :

```powershell
python .\tools\capcut_split.py inspect "C:\chemin\vers\mon-projet" --json
```

## Simuler une découpe

Les positions sont exprimées en secondes ou en timecode. Elles sont arrondies
à l’image la plus proche selon le FPS du projet.

```powershell
python .\tools\capcut_split.py split "C:\chemin\vers\mon-projet" --at 5,12.5,00:00:21.300
```

Sans `--apply`, aucun fichier n’est modifié.

Le contrôle peut aussi être lancé explicitement et produire uniquement un plan
machine-lisible :

```powershell
python .\tools\capcut_split.py preflight "C:\chemin\vers\mon-projet" --at 5,12.5 --json
```

Le registre des adaptateurs connus est consultable sans projet :

```powershell
python .\tools\capcut_split.py adapters --json
```

Par défaut, l’index `0` désigne la première piste vidéo. Pour choisir une
autre piste :

```powershell
python .\tools\capcut_split.py split "C:\chemin\vers\mon-projet" --at 5,12.5 --track-index 1
```

Pour appliquer réellement :

```powershell
python .\tools\capcut_split.py split "C:\chemin\vers\mon-projet" --at 5,12.5 --apply
```

Fermer complètement CapCut avant cette commande. Une copie complète du
dossier est créée avant l’écriture. Pour un projet situé dans le dossier
CapCut officiel, elle est placée dans `CapCut\User Data\CapCut-Draft-Backups`
afin de ne pas apparaître comme un second projet dans la liste CapCut. Pour un
projet de test externe, elle est placée à côté du dossier du projet.

`--apply` ne réutilise jamais un ancien dry-run. Il relance le contrôle, vérifie
que CapCut est fermé, relit les timelines, compare les empreintes au snapshot
du contrôle, crée la sauvegarde, puis vérifie encore l’empreinte avant chaque
remplacement. Si un contrôle échoue, aucun fichier du projet n’est modifié.

## Architecture de compatibilité

Le registre est dans `tools/capcut_adapters.py`. Chaque `AdapterSpec` déclare :

- `app_source` et système d’exploitation ;
- versions de schéma ;
- intervalle numérique de versions CapCut ;
- opérations autorisées (`inspect`, `split`, puis d’autres plus tard).

Avant une écriture, le préflight lit et contrôle :

1. la version installée dans le registre Windows ;
2. `platform.app_version` du projet ;
3. `last_modified_platform.app_version` s’il existe ;
4. la version de schéma du JSON ;
5. les copies de timeline présentes dans le dossier ;
6. la compatibilité de l’opération demandée ;
7. la durée, les pistes, les positions et le résultat calculé en mémoire.

La comparaison utilise des versions numériques, jamais l’ordre lexical des
chaînes. Une version non reconnue provoque un refus d’écriture.

### Ajouter un adaptateur pour une nouvelle version

1. Copier un petit brouillon de test créé dans la nouvelle version, avant et
   après une coupe manuelle ; ne pas modifier le brouillon de production.
2. Ajouter une nouvelle `AdapterSpec` dans `default_registry()` avec un nouvel
   identifiant, même si le schéma semble proche de l’ancien.
3. Ajouter une fixture et un test qui prouvent la sélection de l’adaptateur et
   les champs préservés par l’opération.
4. Ajouter l’opération uniquement après comparaison des JSON et vérification
   d’une réouverture dans CapCut.
5. Tant que ces tests ne sont pas validés, laisser l’adaptateur absent : le
   système doit rester en lecture seule pour cette version.

Ne pas élargir `capcut-windows-9.2.x` pour couvrir une version inconnue. Un
adaptateur par famille de schéma permet de retirer ou corriger une version sans
risquer les anciennes.

## Validation avant d’élargir le périmètre

Créer dans CapCut un petit projet de test, faire une coupe manuelle, fermer
CapCut, puis comparer les fichiers du projet avant et après. Cette comparaison
permettra de confirmer les champs exacts utilisés par CapCut 9.2 et de décider
si les pistes audio et texte doivent être séparées avec la vidéo.
