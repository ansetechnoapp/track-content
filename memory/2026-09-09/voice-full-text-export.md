# Audit du texte intégral et export audio — 9 septembre 2026

## Contexte

Le module « Nettoyage voix off » affichait un lecteur de test court après la saisie du texte. La narration complète n’était pas clairement distinguée de cet extrait et l’action d’export reposait uniquement sur un lien audio entre deux ports locaux.

## Symptôme observé

La capture montrait un audio d’environ quatre secondes et le texte complet n’était pas encore identifiable comme ayant été envoyé à la synthèse. Aucun téléchargement fiable de la narration complète n’était disponible depuis l’interface.

## Cause confirmée

Le bouton de test utilise volontairement `buildTtsPreviewText`, donc il ne synthétise qu’un extrait. La génération complète existait, mais sa réponse ne contenait aucun contrôle de couverture du texte. Le lien `download` pointait directement vers le serveur audio local `127.0.0.1:8789`, ce qui pouvait ouvrir le lecteur sans déclencher un téléchargement depuis l’application `localhost:3100`.

## Résolution appliquée

- Le libellé de l’interface précise que le premier audio est uniquement un extrait et que la deuxième étape génère tout le texte collé.
- Le serveur TTS renvoie `textAudit` avec le nombre de caractères, de mots, de paragraphes et une empreinte SHA-256 du texte normalisé envoyé à Edge TTS.
- Le client compare les trois compteurs et l’empreinte du texte saisi avec la réponse serveur avant de considérer la narration complète comme valide.
- Le résultat complet affiche « AUDIT DU TEXTE INTÉGRAL » avant l’action de nettoyage.
- L’export de la narration complète et de la voix nettoyée récupère le fichier en `blob`, crée un téléchargement local nommé et libère l’URL temporaire après clic.

## Prévention à conserver

Toujours séparer visuellement l’extrait de validation et la narration complète. Ne jamais afficher une narration comme complète sans compter et comparer le texte réellement envoyé. Toute action d’export audio doit rester accessible depuis l’interface et ne pas dépendre uniquement de l’attribut `download` sur une URL d’un autre port local.

## Validation réalisée

- `pnpm typecheck` : réussi.
- Contrats voix/TTS ciblés : 9 tests réussis ; contrats speech/voix : 7 tests réussis.
- `pnpm build` : réussi.
- Test HTTP local réel sur un serveur temporaire : 119 caractères, 18 mots et 2 paragraphes audités avec empreinte retournée ; fichier MP3 servi en `audio/mpeg`, 43 056 octets.
- Le serveur temporaire a été arrêté après le contrôle. L’ancienne instance du serveur utilisé par le navigateur a ensuite été redémarrée pour charger le contrat corrigé.

## Limite connue

L’audit confirme que le texte complet a bien été accepté et transmis au moteur TTS ; il ne remplace pas l’écoute humaine de la narration avant son utilisation dans CapCut.

## Complément — audit senior et correction de robustesse

L’audit a confirmé le contrat client/serveur, le calcul identique des compteurs et l’export par `blob`. Deux fragilités ont été corrigées : l’absence éventuelle de `crypto.subtle` ne bloque plus une génération dont les compteurs restent cohérents, et un échec de téléchargement TTS passe maintenant en état d’erreur visible dans l’interface.

Validation finale : `pnpm typecheck`, lint ciblé sur le composant et le serveur, 13 contrats voix/TTS et `pnpm build` réussis. La suite globale reste à 203/205 : les deux échecs sont les tests CapCut qui refusent normalement d’écrire lorsque CapCut est ouvert.

## Audit senior complémentaire — contrôle du service actif et du fichier audio

Le service qui répondait sur le port utilisé par l’interface était une ancienne instance du serveur. Son endpoint de santé indiquait seulement que le moteur TTS était prêt ; il ne signalait pas que le contrat d’audit et d’export avait changé. Le service a été redémarré après vérification de son PID et de son port.

La correction ajoute `apiVersion: full-text-audit-v2` et `supportsFullTextAudit` à la santé TTS. L’interface bloque désormais un serveur obsolète avec un message explicite au lieu de laisser l’utilisateur cliquer puis afficher une erreur générique. La réponse de génération inclut aussi `audioAudit` : taille du MP3, durée et présence d’une piste audio détectée par FFmpeg. Le client refuse un fichier vide ou illisible avant d’afficher la narration comme prête et affiche ces preuves dans le panneau.

Validation de bout en bout sur le texte de référence : 964 caractères, 159 mots, 4 paragraphes ; réponse HTTP 200 ; MP3 de 274 176 octets et 45,696 secondes ; route audio en `audio/mpeg`, réponse HEAD 200 et CORS autorisé pour `http://localhost:3100`. Une vérification Whisper par fenêtres a confirmé la présence du début et de la fin du texte ; la reconnaissance intégrale reste un contrôle indicatif, car le modèle local peut s’arrêter sur des phrases répétées. L’écoute finale reste obligatoire.

Validation après correction : `pnpm typecheck`, lint ciblé, 13 contrats voix/TTS, génération HTTP réelle sur le nouveau serveur, et santé du serveur actif 8789 avec `full-text-audit-v2`.

## Correctif UI du bouton de test vocal

### Faits observés

Les captures montraient que « Tester la voix » était rendu `disabled` : l’interface attendait l’état TTS `ready`, tandis que la vérification du serveur pouvait rester sans fin si le port local ne répondait pas. Le style appliquait aussi un curseur d’attente à tout bouton désactivé, y compris quand le moteur était hors ligne.

### Cause confirmée

Les appels de santé et la requête TTS du navigateur n’avaient pas de délai maximal. Un serveur local indisponible ou bloqué laissait donc l’état de vérification ou de génération affiché trop longtemps et empêchait un clic utile.

### Résolution appliquée

- Ajout d’un délai de 8 secondes pour les contrôles de santé locaux.
- Ajout d’un bouton « Réessayer » lorsque le moteur est hors ligne, ancien ou encore en vérification.
- Ajout de délais explicites pour l’extrait vocal (120 secondes) et la narration complète ; l’expiration affiche un message exploitable.
- Remplacement du curseur `wait` par `not-allowed` pour les boutons désactivés.

### Validation réalisée

Le bouton est redevenu activable dès qu’un texte est saisi et que le serveur TTS répond. Un test navigateur local a généré un extrait « Bonjour, ceci est un test de la voix. » en français avec la voix Rémy ; `pnpm typecheck`, lint ciblé, 10 contrats voix/TTS et `pnpm build` sont réussis.

## Suppression définitive de l’extrait tronqué

### Faits observés

L’utilisateur collait une narration de près de 1 000 caractères, puis lançait le seul lecteur visible. Celui-ci durait environ quatre secondes et ne lisait que la première phrase, alors que l’attente explicite est que toute action de génération lise l’intégralité du texte inséré.

### Cause confirmée

Le premier bouton appelait encore `buildTtsPreviewText`, qui limite volontairement le texte à 180 caractères. Le second bouton de narration complète créait un parcours à deux générations, restait conditionné par l’écoute de l’extrait et n’était pas assez visible dans l’écran capturé.

### Résolution appliquée

- Suppression du parcours de test court et de tous ses états client dans le panneau voix off.
- Une seule action, « Générer et lire tout le texte », envoie directement `ttsText.trim()` au service TTS avec le délai de génération complète.
- Le lecteur produit est identifié comme « Lecture de tout le texte » et conserve l’audit caractères, mots, paragraphes, durée et taille audio.
- Toute modification du texte, de la langue, de la voix ou des réglages invalide toujours le résultat précédent afin d’empêcher la réutilisation d’un audio qui ne correspond plus au formulaire.

### Prévention à conserver

Ne pas réintroduire de lecteur tronqué dans le parcours principal. Si un échantillon vocal devient nécessaire, il doit être présenté comme une fonction optionnelle séparée et ne doit jamais être confondu avec l’action qui lit le texte de narration.

### Validation réalisée

- TypeScript sans émission : réussi.
- ESLint ciblé : réussi.
- 14 tests voix/TTS ciblés : réussis.
- Test HTTP sur le texte de référence : 966 caractères, 154 mots, 4 paragraphes, MP3 de 272 592 octets et 45,43 secondes.
- Test navigateur sur un texte dépassant l’ancienne limite : 484 caractères, 77 mots, 3 paragraphes, audio de 25 secondes et 148 Ko ; aucun libellé « TEST COURT » n’est rendu.
- Build de production Vinext : réussi.

## Bouton de génération rendu invisible dans le panneau intégré

### Faits observés

La capture utilisateur montrait l’action de génération tout en bas du formulaire, avec un texte blanc presque invisible sur fond blanc. Le bouton existait dans l’arbre d’accessibilité mais n’était pas repérable visuellement.

### Cause confirmée

Le panneau voix off intégré est rendu hors de `.ccs-shell`, qui portait jusque-là les variables `--ccs-ink`, `--ccs-line` et `--ccs-lime`. La règle `background: var(--ccs-ink)` devenait donc invalide et le fond restait transparent. Sa position après les réglages accentuait l’impression qu’il était caché.

### Résolution appliquée

- Définition des variables de thème directement sur `.ccs-voice-panel`, avec une variante sombre dédiée.
- Placement de « Générer et lire tout le texte » immédiatement sous les choix langue/voix, avant les réglages détaillés.
- Contraste explicite du bouton actif et de son état désactivé pour que l’action reste visible pendant la vérification du moteur.

### Prévention à conserver

Tout module qui consomme les tokens `--ccs-*` doit être descendant de `.ccs-shell` ou définir ses propres variables à sa racine. Toute action principale doit rester visible avant les sections de réglages longues et être vérifiée avec les styles calculés du navigateur.

### Validation réalisée

Le contrôle navigateur a confirmé un fond calculé `rgb(23, 24, 38)`, un texte blanc, une largeur pleine et un bouton activable avec un texte de 469 caractères. TypeScript sans émission, contrats voix/TTS, ESLint ciblé et build de production Vinext sont réussis après ce correctif.
