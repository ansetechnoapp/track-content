# Visionnage Vidéo Cloud, Inspiration & Audit A/B (`cloud_vision_inspiration_audit`)

## Objectif & philosophie (Monétisation YPP)

Ce skill pilote le moteur natif `vision_missions` pour obtenir une lecture **réelle** (image en mouvement, texte à l'écran, voix, musique et SFX) de vidéos de référence et de nos propres montages.

- **Mot d'ordre absolu : Inspiration → Surpassement (zéro clonage).** Toujours croiser au moins **3 créateurs distincts** (1 mécanisme distinctif max par créateur dans la Matrice de Surpassement).
- **Moteur 1 par défaut (`gemini_api_free`, 0 clic) :** gère les URLs YouTube publiques, les aperçus 360p `NativeUnified` avec bande de contrôle 24 px, et les MP4 TikTok une fois le fichier attaché.
- **Moteur 2 en relais (`File Cloud` + `_vision_inbox`) :** dès qu'un quota 429 est atteint ou que l'utilisateur choisit Gemini Web, Rust génère les petits lots de copie (`1` vidéo complète `>= 8 min` ou MP4, ou `<= 3` liens YouTube `<= 30 min`) et ingère automatiquement les `.json`/`.zip` déposés dans `_vision_inbox`.

## Commandes CLI exactes

```text
track-content-desktop --compact vision cache-status <channel-id>
track-content-desktop --compact vision ensure <request.json>
track-content-desktop --compact vision list [--state ready_chat|accepted]
track-content-desktop --compact vision show <mission-id> [--video <video-ref>] --section summary|hook|plans|son|corrections|surpass [--from <ms> --to <ms>]
track-content-desktop --compact vision apply <mission-id> [--user-authorization "<mots exacts>"]
track-content-desktop --compact vision poll-inbox [--force]
track-content-desktop --compact vision outbox push [--mission-id <id>] [--project-id <id>] [--resolution <240|360>] [--no-storyboard] [--force]
track-content-desktop --compact vision outbox status [--project-id <id>]
track-content-desktop --compact vision outbox purge (--project-id <id> | --all)
```

## Boîte d'envoi autonome `_vision_outbox/` (Lot V6 · multi-projets & quota Drive)

- **Cloud Review Pack autonome :** `vision outbox push` publie dans `_vision_outbox/<projectId>/` un dossier fixe écrasé en place contenant `preview.mp4` (240p ultra-léger ou 360p équilibré, avec bande de contrôle 24 px), `storyboard.zip` (si exporté), `INSTRUCTIONS.md` (auto-porteur pour tout chat Cloud vierge) et `manifest.json` (`status: "ready"`), puis met à jour `_vision_outbox/INDEX.json` en dernier.
- **Protection du quota Drive (10+ projets actifs) :** plafond dur de **4 projets** avec binaires lourds simultanés et **180 Mio** cumulés, éviction LRU automatique (missions acceptées → expirées > 48 h → plus anciennes), politique anti-corbeille (`DELETE` permanent API v3 / troncature 0 o Drive Desktop), et purge automatique des binaires dès qu'un rapport est accepté par `_vision_inbox/`.

## Cadence en 3 temps (sans alourdir les épisodes courants)

1. **Étape 01 (Niche, périodique) :** lancer `vision cache-status <channel-id>`. Si `needsRefresh == false`, consommer directement la couche d'inspiration déjà en cache. Ne lancer une mission `niche_inspiration` qu'au bootstrap, après 45 jours, après 10 épisodes, ou sur nouvel outlier.
2. **Étape 12 (Hook 0–30 s fini) :** après avoir rendu le pilote 30 s complet (avec animations et SFX) via `NativeUnified` (jamais `fast-preview`) et vérifié les `autoChecks` locaux gratuits, appeler `vision ensure`. En l'absence de moteur disponible, poursuivre sans blocage (`skipped`).
3. **Étape 15 (Audit Final A/B avant Étape 16) :** lancer l'audit sur l'aperçu complet 360p, lire uniquement `vision show <id> --section corrections`, appliquer les corrections P0/P1 groupées puis faire revérifier les seules plages modifiées (2 cycles max).

## Garde-fous stricts

- **Zéro prompt libre rédigé par l'agent local :** les grilles (`rubricSha256`) et prompts de lot sont produits exclusivement par Rust.
- **Zéro rapport creux :** tout rapport sans codes de bande 24 px, avec couverture `< 95 %` ou outil hors liste fermée est automatiquement rejeté (`partial`/`rejected`).
- **Mission close seulement si tout est vu :** chaque vidéo doit être décrite en entier (Hook seconde par seconde, puis vidéo entière ou tranches de 4 min). Tant qu'il en manque, `vision show <id>` liste les tranches attendues dans `progress`.
- **Autorité humaine respectée :** `vision apply` suit `vision_policy_v1`. Avec « Continuer auto » sur Non, la mission attend le clic de l'utilisateur ; `--user-authorization` ne sert qu'à transmettre ses mots exacts. Activer un interrupteur Vision l'exige aussi. L'étape 16 reste toujours à valider dans le plan. `vision apply` ne mute jamais `niche_style` ni `niche_skill` automatiquement.
