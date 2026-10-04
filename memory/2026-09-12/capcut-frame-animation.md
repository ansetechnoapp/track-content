# Animation des captures CapCut

## Contexte

Le 12 septembre 2026, l’outil demandé « captures de timeline → animation MP4 → insertion CapCut » a été implémenté sur la surface prioritaire `/tools`.

## Symptôme observé

L’interface ne proposait pas de lecture des portions vidéo déjà importées dans un brouillon CapCut, ni de capture automatisée, de templates d’animation ou de réinsertion contrôlée.

## Cause confirmée

Les données CapCut nécessaires sont présentes dans `draft_content.json` : matériaux vidéo, occurrences de segments, `source_timerange`, `target_timerange`, vitesse et transformations. FFmpeg local est disponible, mais l’encodeur `libx264` n’est pas installé dans le binaire de cette machine ; `mpeg4` est donc sélectionné automatiquement.

## Résolution

- Ajout de `app/components/capcut-frame-animation-studio.tsx` dans `/tools` avec sélection de projet, médias, modes single/multi/batch, cadence automatique 2 images/s (30–150), durée 1–5 secondes, aperçu des captures, six templates, éditeur visuel et import/export JSON.
- Ajout de `app/domain/frame-animation.ts`, de la persistance Redux des templates personnalisés et des endpoints RTK Query associés.
- Ajout de `tools/capcut-frame-animation-service.mjs` : regroupement des vidéos physiques, lecture des occurrences timeline, extraction JPG automatisée, génération MP4 et clips audio optionnels centrés sur les captures.
- Ajout des routes locales `/api/capcut/frame-animation/*` et du centre de résultats vidéo téléchargeable.
- L’insertion crée une copie CapCut via `cloneSpeechCapcutProject`, ajoute une piste vidéo dédiée et laisse le brouillon original intact. Le remplacement d’une liaison Studio demande confirmation.

## Prévention

Toujours sélectionner explicitement le `draftId` et les `mediaId`, bloquer les sources absentes ou non décodables, produire un aperçu MP4 avant insertion et ne jamais écrire dans le brouillon original. Les effets/keyframes non reproduits restent signalés comme avertissements.

## Validation

`pnpm exec tsc --noEmit`, ESLint ciblé et `pnpm run build` réussis. Le projet CapCut `19387F50-FC56-4318-894A-AC07814E3BC5` a exposé six vidéos lisibles ; une session de 30 captures puis un MP4 local 1 seconde ont été générés et servis par les nouvelles routes.

## Limites / risques

Le rendu local est CPU-only et peut prendre plusieurs dizaines de secondes pour 30 captures. Les effets propriétaires CapCut restent hors périmètre et sont signalés. L’insertion exige que CapCut soit fermé.

## Audit senior / corrections du 12 septembre 2026

### Faits observés

- Le mode « Une vidéo » pouvait conserver plusieurs médias sélectionnés et produire une séquence combinée malgré son libellé.
- L’interface supprimait les espaces du titre avant l’appel d’insertion, ce qui contournait le contrôle de titre exact attendu pour une copie CapCut.
- Les champs mouvement et transition des templates n’étaient pas tous répercutés dans le rendu MP4.
- La validation FFmpeg d’une même source était relancée à chaque rapport/session.
- Une capture/rendu synchrone aurait dépassé les délais HTTP sur la machine CPU-only ; un test de rendu a aussi révélé que le filtre `eq` n’existait pas dans le binaire local.
- Les segments masqués, les alias matériau ambigus et les MP4 audio-only devaient être refusés avant toute capture.

### Résolution

- Sélection mono rendue exclusive dans l’interface et refusée côté service si plusieurs `mediaIds` arrivent en mode `single`.
- Titre brut transmis au service ; le service refuse désormais tout titre vide ou modifié implicitement.
- Le titre Studio actif reste le choix par défaut même si les données arrivent après le montage du composant, sans effet React qui réécrit l’état utilisateur.
- Rendu FFmpeg raccordé aux mouvements `zoom-in`, `zoom-out`, `pan` et aux transitions visuelles `flash`, `crossfade`, `slide`. Le choix de mise en page est normalisé dans le domaine.
- Les filtres vidéo ont été alignés sur les filtres réellement présents dans le binaire FFmpeg local (`hue`, `colorlevels`, `fade`, `tmix`, `tblend`) ; les recherches inversées évitent désormais le timestamp EOF.
- Cache borné de validation de décodage par chemin, taille et date de modification.
- Capture et rendu sont maintenant des jobs asynchrones journalisés (`session.json`/`render.json`) avec progression, polling RTK Query et reprise sûre après redémarrage ; un job interrompu devient `failed` avec une cause explicite.
- Les templates sont normalisés côté serveur ; fond/accent, grilles, cadres, saturation, opacité, zoom/crop, positions, espacement et nombre d’images fortes sont bornés et appliqués. Le filtre indisponible `eq` a été remplacé par `hue`.
- Les portions invisibles, références matériau ambiguës et sources non vidéo/non décodables sont bloquées avec un message visible dans `/tools`. Les timestamps sont bornés à la durée réelle du fichier.
- Aucun brouillon CapCut n’est plus choisi implicitement dans l’inventaire ; une modification des sources ou paramètres de capture invalide la session précédente, et les erreurs RTK/API conservent leur message utile dans l’interface. Le batch expose tous ses fichiers et les artefacts gardent la liste complète.

### Validation

`pnpm exec tsc --noEmit`, ESLint ciblé (0 erreur), `node --check` des deux services, `pnpm exec node --test tests/*.test.mjs tests/*.test.ts` (248/248) et `pnpm run build` sont réussis. Sur le projet réel `19387F50-FC56-4318-894A-AC07814E3BC5`, une session asynchrone de 30 captures est passée `capturing → ready`, puis un rendu `rendering → completed` 1080×1920/30 fps. Après redémarrage du service, la session et le rendu sont restés consultables. Les variantes filmstrip/collage/cards/photo-montage, mouvement/flash et la piste audio AAC ont été rendues et contrôlées avec ffprobe. Une requête `single` avec deux sources répond 422 ; un rendu lancé avant `ready` répond 422.

### Prévention

Les invariants d’interface doivent être répétés dans le service local : une sélection utilisateur ne suffit jamais comme garde métier. Toute option de template exposée doit modifier le rendu ou être retirée de l’éditeur. Les opérations FFmpeg longues doivent rester asynchrones et leurs fichiers ne doivent être servis qu’une fois le job terminé ; un redémarrage ne doit jamais transformer une opération interrompue en succès.

## Précision de l’audit du 4 octobre 2026

La phrase de l’audit senior selon laquelle les erreurs RTK/API conservaient leur message utile couvrait les erreurs des mutations et les jobs terminés en échec, mais pas les erreurs de lecture/polling RTK Query. Ces dernières sont maintenant visibles avec reprise; voir [Requêtes et reprise d’erreur de l’animation des captures](../2026-10-04/frame-animation-query-error-states.md).
