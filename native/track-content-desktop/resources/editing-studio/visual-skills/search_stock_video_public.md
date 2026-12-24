# Recherche Stock Vidéo & B-Roll Public (`search_stock_video_public`)

## Objectif & périmètre

Ce skill permet de rechercher, filtrer et télécharger des B-rolls vidéo et photos libres de droits depuis Pexels, Pixabay, Mixkit et Coverr via le navigateur CEF intégré (`chrome_sites`) ou les adaptateurs natifs sans clé payante, puis de les importer proprement dans le hub média.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
track-content-desktop --compact editing-studio script-visuals transfer --project <id> --composition <id>
```

## Procédure étape par étape

1. **Formuler des requêtes ciblées en anglais** : traduire l'intention du beat en 2 à 3 mots-clés concrets (ex. `server room dark`, `typing laptop closeup`) pour maximiser la pertinence sur Pexels/Pixabay/Mixkit/Coverr.
2. **Filtrer le format et la durée** : privilégier les rushs 1080p/4K au ratio 16:9 (ou 9:16 pour Shorts) d'une durée utile d'au moins 3 secondes, sans filigrane ni texte incrusté.
3. **Télécharger dans le hub média** : enregistrer le fichier localement dans `medias/<folderId>/01_sources/`, noter l'URL source, l'auteur et la licence libre.
4. **Valider et transférer** : vérifier la couverture avec `editing-studio script-visuals check`, puis poser les B-rolls sur la timeline via `script-visuals transfer`.

## Pièges à éviter & critères de vérification

- **Ne jamais utiliser de navigateur externe** : passer uniquement par les adaptateurs natifs ou le CEF intégré.
- **Éviter les B-rolls génériques répétitifs** : ne pas réutiliser deux fois le même plan dans un épisode.
- **Critère de validation** : fichier vidéo local lisible, sans watermark, licence libre vérifiée.

## Procédure opérationnelle complète

Utiliser ce skill pour trouver des **plans vidéo HD/4K modernes et photos contemporaines** libres de droits et sans filigrane.

### Règle navigateur critique

- **Aucun navigateur externe** (`chrome`, `edge`, `playwright` autonome) n'est autorisé.
- Utiliser soit l'**API Sites native** (`sites` CLI, pour Pixabay quand `preflight` = `ready`), soit le **navigateur CEF intégré** (`agent-control.mjs broll-*` sur le profil `Recherche B-roll`).

### Arbre de décision rapide

1. **Pixabay (API structurée d'abord si clé enregistrée dans Windows)** :
   ```powershell
   TrackContentDesktop.exe sites preflight <request.json>
   ```
   - Si `ready` : soumettre `media.search` (`media_type: "videos"` ou `"photos"`) puis `media.download` (`best_available`). Les résultats identiques sont mis en cache 24 h (100 req/min max).
   - Si `blocked` (clé absente) ou besoin de voir les cartes visuellement : basculer vers CEF `broll-search pixabay`.
2. **Pexels** : l'émission de nouvelles clés API est suspendue → utiliser le parcours public CEF (`broll-search pexels`).
3. **Mixkit** : utiliser la route publique `discover` via CEF (`broll-search mixkit`). *Attention : `/search/?s=` renvoie 404.*
4. **Coverr** : utiliser la page publique via CEF (`broll-search coverr`) et lire le MP4 `cdn.coverr.co` via `broll-inspect coverr`. **Ne pas utiliser l'API/MCP Coverr** pour un projet commercial tant que le conflit de licence API persiste.

### Procédure CEF intégrée (`agent-control.mjs`)

1. Démarrer Desktop + CEF (y compris récupération forcée si un ancien processus est bloqué) puis vérifier le catalogue :
   ```powershell
   node native/track-content-desktop/agent-control.mjs browser-ensure --browser-profile "Recherche B-roll" --force
   node native/track-content-desktop/agent-control.mjs status
   node native/track-content-desktop/agent-control.mjs broll-catalog
   ```
2. Lancer une recherche ciblée (mots-clés anglais concrets : `action + sujet + cadrage + ambiance`) :
   ```powershell
   node native/track-content-desktop/agent-control.mjs --orientation horizontal --resolution 4k broll-search pexels "forest road aerial"
   node native/track-content-desktop/agent-control.mjs --resolution 4k broll-search pixabay "forensic laboratory"
   node native/track-content-desktop/agent-control.mjs broll-search mixkit "rain window night"
   node native/track-content-desktop/agent-control.mjs broll-search coverr "ocean waves sunrise"
   ```
3. Lire les cartes (sans recharger la page) :
   ```powershell
   node native/track-content-desktop/agent-control.mjs broll-results pexels <target_id> --limit 10
   # Ou collecter avec défilement borné en filtrant les cartes payantes/sponsorisées :
   node native/track-content-desktop/agent-control.mjs broll-collect pexels <target_id> --limit 15 --scrolls 2 --output work/research/pexels-cards.json --summary
   ```
4. Inspecter uniquement les 1–2 fiches retenues pour obtenir l'URL MP4 réelle et les métadonnées `VideoObject` :
   ```powershell
   node native/track-content-desktop/agent-control.mjs broll-open pexels "<URL-fiche>"
   node native/track-content-desktop/agent-control.mjs broll-inspect pexels <new_target_id> --output work/research/pexels-detail.json --summary
   ```

### Règles anti-bruit et CAPTCHA

- **CAPTCHA / Cloudflare (`status: "challenge"` ou `BROWSER_MANUAL_HANDOFF`)** : ne jamais tenter de contourner. Demander à l'utilisateur de valider dans l'onglet ouvert, attendre sa confirmation, puis exécuter `browser-mode controlled` et `broll-resume <fichier-observation.json>`.
- **Exclusions systématiques** :
  - Pexels / Pixabay : ignorer les cartes promotionnelles **Canva**, **iStock**, **Shutterstock**.
  - Mixkit : ignorer les carrousels **Envato** et vérifier que la fiche indique bien *Mixkit Stock Video Free License* (pas *Restricted*).
  - Coverr : ignorer **Coverr+** / Shutterstock et relever `ai_generated: true` si indiqué.
- **Acquisition finale** : inscrire l'URL CDN observée (`videos.pexels.com`, `cdn.pixabay.com`, `assets.mixkit.co`, `cdn.coverr.co`) dans un manifeste `track-content-media-acquisition-v1` et exécuter `pnpm run video:media-research --manifest <m.json> --local-project-id <folderId> --acquire`.

### Pistes complémentaires (testées en vague 3)
- `dareful.com` répond HTTP 200 sans Cloudflare (vidéos 4K nature, licence **CC BY 4.0** — crédit auteur obligatoire).
- `videvo.net` et `mazwai.com` renvoient HTTP 403 en script direct → consulter uniquement via CEF intégré et vérifier la licence par fiche (Videvo mêle CC0, CC-BY et *Editorial Only*).
