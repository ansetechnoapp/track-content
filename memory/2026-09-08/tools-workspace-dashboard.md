# Dashboard séparé des outils — 8 septembre 2026

## Contexte

- Track Content Studio, séparation de l’espace Outils et du parcours du contenu demandée le 8 septembre 2026.
- L’ancienne sidebar de `/studio` affichait les cinq outils sous « OUTILS », dans la même navigation que Brouillons, Idée, Production, Opérations, Motion et Atlas.

## Symptôme observé

- Les outils n’avaient pas de dashboard indépendant.
- La navigation desktop et mobile mélangeait les surfaces de production et les modules de préparation vidéo.
- Les anciennes URLs `/v2/speech`, `/v2/captures`, `/v2/voice` et `/v2/capcut` pointaient encore vers le shell Studio commun.

## Cause confirmée

- `unified-studio-shell.tsx` rendait simultanément le parcours du contenu et les cinq outils dans une seule sidebar.
- La session de navigation utilisait une seule clé `sessionStorage`, ce qui ne permettait pas de conserver séparément la dernière vue du contenu et celle des outils.

## Résolution

- Ajout de la route authentifiée `/tools` avec dashboard à cinq cartes et shell Outils dédié.
- `/studio` conserve le parcours du contenu et expose uniquement un accès séparé vers l’espace Outils.
- Les outils conservent leurs composants métier, leurs actions contextuelles, le projet actif et les identifiants CapCut.
- Ajout de `toolsHref` et de clés `sessionStorage` distinctes pour le contenu et les outils.
- Correction d’audit : la navigation dashboard conserve aussi `capcutDraftId` et `capcutMediaId`, avec un ordre d’URL canonique stable.
- Correction d’audit : le shell attend l’hydratation de la route avant d’afficher le workspace, afin d’éviter un flash de la dernière vue Redux du Studio sur `/tools`.
- Correction d’audit approfondi : chaque session est normalisée dans son workspace ; une session `tools` ne peut plus réintroduire une vue de contenu, et l’inverse retombe sur l’Inbox.
- Correction d’audit approfondi : un `tool` inconnu sur `/tools` est réécrit vers le dashboard canonique en conservant le projet et les identifiants CapCut.
- Correction d’audit approfondi : l’ancienne valeur `tool=analyse-cto` est traitée comme un outil legacy pendant la canonisation, pour éviter qu’elle n’affiche le dashboard avec une URL d’outil.
- Correction d’audit approfondi : la fermeture du menu mobile rend le focus au bouton d’ouverture, et les cartes ont des noms accessibles distincts ainsi qu’un état honnête sans projet.
- Correction d’audit approfondi : la redirection d’authentification de `/tools` conserve la query string afin de ne pas perdre le contexte demandé.
- Les anciennes routes outils redirigent vers `/tools`, et les liens internes `environment: "tools"` traversent désormais cette frontière.
- Ajout des styles desktop/mobile et des contrats de navigation, d’URL et de responsive.

## Prévention

- Ne pas réintroduire d’outil individuel dans « PARCOURS DU CONTENU ».
- Toute nouvelle surface de préparation vidéo doit être enregistrée dans `TOOL_OPTIONS`, le dashboard `/tools`, la sidebar Outils desktop et le menu mobile Outils.
- Garder les contextes de session content/tools séparés et ne jamais placer de fichiers ou objets CapCut dans Redux.

## Validation

- `pnpm typecheck` : réussi.
- `pnpm lint` : réussi.
- `pnpm build` : réussi ; les routes `/studio` et `/tools` sont générées.
- Contrats ciblés Studio/session : réussis, dont URL `/tools?tool=...`, conservation des identifiants et responsive du dashboard.
- Contrats ciblés après audit : 29/29 réussis ; la garde `routeReady` et la conservation des identifiants dashboard sont couvertes.
- Contrats ciblés après audit approfondi : 30/30 réussis ; isolation des sessions, query string d’authentification, état sans projet, noms accessibles et URL outil invalide couverts.
- Contrôle navigateur local : dashboard visible, cinq cartes visibles, URL `tool=unknown` canonisée, Capture vidéo source ouverte avec `tool=captures`, redirection `/v2/captures` vérifiée avec `projectId`, `capcutDraftId` et `capcutMediaId` conservés, retour vers `/studio`, aucun log navigateur d’erreur.
- `pnpm test` après audit : 190 tests réussis sur 193 ; les trois échecs concernent uniquement des tests CapCut existants qui refusent de créer un brouillon parce que CapCut est ouvert. La garde destructive n’a pas été contournée.

## Limites / risques

- Le contrôle navigateur intégré ne permettait pas de forcer une largeur de viewport de 375 px ; le responsive mobile est couvert par les règles CSS et les contrats statiques existants.
- Le serveur local de production redirige vers une route d’authentification 404 ; la vérification a donc été réalisée avec le serveur de développement local, sans transmission de données externes.
