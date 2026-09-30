# Architecture de Track / Content

## Position CTO

Le produit est un outil de veille, de comparaison et d’analyse éditoriale
YouTube gratuit. Sa contrainte principale est un budget de 0 € : aucune
dépendance à une API payante, à un abonnement vidéo ou à un service externe
obligatoire. Le système doit donc rester utile en développement local, puis
exploiter D1 uniquement quand le binding gratuit est disponible.

## Flux applicatif

```text
Navigateur
  -> TrackDashboard / Watchlist / Comparaison / Recherche / Vidéo
  -> useChannelTracker
  -> client API (/api/track, /api/history, /api/channels, /api/compare, /api/research, /api/videos)
  -> services d’analyse
  -> adaptateurs publics YouTube + dépôts isolés par utilisateur
  -> réponse normalisée ChannelData / Snapshot

Worker planifié
  -> scheduler-service (cron quotidien gratuit)
  -> chaînes suivies actives de tous les utilisateurs
  -> tracking-service
  -> capture D1 ou mémoire locale séparée par utilisateur
```

## Règles de séparation

1. `app/domain/` ne connaît ni React, ni HTTP, ni Cloudflare.
2. `app/features/tracking/` contient le cas d’usage côté navigateur : états,
   formatage, cache local et contrats de réponse.
3. `app/server/` orchestre les cas d’usage serveur ; les routes HTTP restent
   minces et ne contiennent pas de logique métier.
4. `app/lib/youtube.ts` est un adaptateur externe isolé. Si la source change
   demain, l’interface `ChannelData` reste stable pour l’interface utilisateur.
5. `app/lib/youtube-parsers.ts` ne fait aucun appel réseau. Les fixtures RSS/HTML
   permettent de détecter les régressions de parsing sans dépendre de YouTube.
6. `app/lib/snapshots.ts` est la frontière de persistance. D1 est utilisé si
   disponible ; le repli mémoire permet de travailler sans service payant.

## Décisions prises

- Le composant de page est maintenant un serveur très fin ; l’interactivité
  est regroupée dans `TrackDashboard`.
- Les appels navigateur sont centralisés dans `api-client.ts` avec gestion des
  erreurs et réponse JSON incomplète.
- L’historique est limité à 365 captures par chaîne dans l’adaptateur D1/mémoire.
- Le collecteur YouTube applique un timeout et limite déjà la quantité de
  publications traitées pour rester raisonnable sur une machine modeste.
- Les parseurs et la normalisation d’URL sont testés hors réseau avec des
  fixtures locales dans `tests/fixtures/`.
- Les types Cloudflare minimaux sont locaux pour éviter d’ajouter une
  dépendance inutile uniquement pour le typecheck.
- Les recherches et rapports vidéo sont persistés par utilisateur ; les
  captions publiques sont prioritaires et le mode local reste optionnel.

## Risques connus

- Les pages publiques YouTube peuvent changer de structure ou bloquer une
  requête. Le collecteur doit donc toujours accepter des champs partiels.
- Le stockage mémoire disparaît au redémarrage d’un Worker sans D1. Ce n’est
  pas un bug de l’interface : c’est le mode de repli sans service persistant.
- Les statistiques publiques ne sont pas équivalentes aux statistiques privées
  YouTube Studio ; l’interface doit conserver les mentions de source et de
  données partielles.
- La watchlist, les comparaisons, recherches et rapports sont privés par
  utilisateur ; leur persistance durable dépend de la présence du binding D1
  sur le Worker déployé.
- Le cron `0 6 * * *` est en UTC ; il correspond actuellement à 07:00 en
  Afrique de Porto-Novo. Le passage à l’heure d’été n’affecte donc pas ce
  réglage fixe.

## Ordre de travail recommandé

1. Stabiliser la collecte publique avec des fixtures HTML/RSS et des tests de
   parsing hors réseau.
2. Ajouter des migrations D1 versionnées et un dépôt testé séparément.
3. Construire les vues de comparaison entre chaînes et de suivi de thèmes.
4. Préparer le pipeline vidéo local en suivant `OUTILS_VIDEO_OPEN_SOURCE.md` ;
   les outils vidéo absents restent facultatifs et gratuits.
