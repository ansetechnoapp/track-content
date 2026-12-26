# Cockpit multi-plateformes — maquettes UI v2 — 26 décembre 2026

## Contexte et statut des preuves

- **Demande :** lots C1, C2a, C3 et C2b de `native/track-content-desktop/docs/multiplatform-cockpit-evolution/`.
- **Références :** captures du build du 26/12/2026 (exécutable isolé, UI v2 de 08:52, WebView2, 1360 × 860, thème sombre), rangées dans `baseline/`.
- **Méthode :** chaque maquette est la vraie page de ce build, avec les nouveaux contrôles ajoutés dans le DOM à partir de ses propres éléments. Les couleurs viennent toutes de `tokens.css`.
- **Données :** chaîne, sessions, chiffres et courbes sont des exemples synthétiques. Aucun appel Google ou TikTok n'a été fait.
- **PNG ignorés par Git :** cette fiche doit suffire sans les images.
- **Validation :** personne n'a encore approuvé ces maquettes. Le code les suit, avec les écarts listés plus bas.
- **Captures du résultat :** 31 images dans `after/`, prises avec le programme final.

## Fiche de chaîne (`WorkspaceHubModal.svelte`)

Images `01` (YouTube) et `02` (TikTok), référence `baseline/02-fiche-chaine.png`.

| Ligne | Gauche | Droite |
|---|---|---|
| 1 | Nom | Slug facultatif |
| 2 | Thématique / niche | Langue |
| 3 | **Plateforme** (YouTube, TikTok) | Format |
| 4 | **Compte public** (`@pseudo`) | **Session du navigateur** |
| 5 | Couleur accent | — |

- « Chaîne reliée : UC… » apparaît en lecture seule quand Google a confirmé l'identifiant.
- « Aucune session » est toujours proposé : jamais de repli sur la session par défaut.
- Choisir TikTok sur une nouvelle chaîne propose 9:16 et 60 s. La durée cible descend à 10 s.
- La liste des chaînes affiche « YouTube · niche » ou « TikTok · niche ».

## Audience de la chaîne (`PlannerChannelPlanView.svelte`)

Images `03` à `06`, référence `baseline/03-plan-chaine.png`. Bandeau compact entre les piliers et la file des sujets.

| État | Sous-titre | Actions | Corps |
|---|---|---|---|
| YouTube connecté (`03`) | YouTube · @compte · mis à jour le … | Synchroniser, Impressions et CTR, Déconnecter | Vues · 28 jours, Durée moyenne vue, Part regardée, Abonnés, CTR miniature |
| YouTube à connecter (`04`) | YouTube · aucun compte connecté | Connecter YouTube | Attente de l'accord Google, Copier le lien, Ouvrir dans la session « … » |
| Nouvelle connexion demandée (`05`) | inchangé | Reconnecter, Déconnecter | Avertissement ; les chiffres enregistrés restent affichés |
| TikTok (`06`) | TikTok · @compte · CSV importé le … | Importer CSV TikTok Studio | Vues importées, Médiane des 20 derniers, Durée moyenne vue, Vue en entier, Abonnés ; courbe d'une vidéo |

- Une valeur absente s'écrit « — », jamais zéro.
- Un pilier en dérive porte « À revoir » ou « Scission conseillée » ; la raison est dans l'infobulle.
- **Défaut corrigé :** un sujet de 45 s s'affichait « 1 min ». Sous 90 s, la durée s'écrit en secondes.

## Veille & Radar (`CreatorsRadarManageDrawer.svelte`)

Image `07`, références `baseline/05-radar-ajouter.png` et `06-radar-url-video.png`. Troisième sous-onglet « Épingler TikTok » : champ « URL de la vidéo TikTok », bouton « Épingler cette vidéo ». Le champ est prérempli si la page active du Navigateur est une vidéo TikTok, et le texte « Page ouverte dans le Navigateur » le signale. Aucune lecture périodique de Chromium.

Ajouts au moment du code, absents de l'image `07` :

- **« Titre (facultatif) »** sous l'adresse. TikTok ne documente plus de titre dans sa réponse publique ; sans titre saisi, la carte porte l'identifiant de la vidéo.
- **Carte :** pastille « TikTok » et date de publication à la place de « 0 vues », car TikTok ne fournit pas ce chiffre.
- **Lecteur :** lecteur officiel de TikTok en 9:16, avec la légende « tiktok.com · Lecteur officiel ». Quand TikTok refuse la lecture, le cadre dit pourquoi et propose « Réessayer ».

## Rail du Navigateur (`NavigatorRail.svelte`)

Images `08` et `08b`, référence `baseline/08-navigateur.png`. Le quatrième raccourci devient « YouTube Studio » ou « TikTok Studio » selon la chaîne active, et s'ouvre dans la session liée. Sans session liée, il s'ouvre dans la session courante.

## Courbe de rétention (timeline de montage)

Images `09` et `10`, référence `baseline/07-montage.png`.

- Bouton « Courbe de rétention » dans la barre d'outils, avant « En-têtes de pistes compacts ».
- Bande de 52 px au-dessus des pistes, fixe pendant le défilement vertical, avec son en-tête « Rétention » et le nombre de vues.
- **Écart avec la spécification :** elle posait le ruban par-dessus les pistes, ce qui cachait la première (36 px). Les pistes sont décalées de 52 px tant que la courbe est affichée.
- Les chutes viennent du calcul Rust ; chacune porte sa perte écrite (« −11 pts »), pas seulement une couleur.
- Le trait jaune marque 30 s (YouTube) ou 3 s (TikTok). Un avertissement signale une durée publiée différente du montage de plus de 1,5 s.

## Vidéo publiée (`PlannerChannelPlanView.svelte`)

Sans maquette préalable. Un sujet publié affiche le champ « Lien YouTube de la vidéo publiée » (ou TikTok) et le bouton « Lier la vidéo », qui devient « Retirer le lien » quand le champ est vidé. `Entrée` valide aussi.

## Comparaison entre le résultat et les maquettes

| Écran | Captures `after/` | Constat |
|---|---|---|
| Fiche de chaîne | `fiche-chaine-tiktok` | conforme à `02` |
| Audience YouTube | `audience-youtube-*` (7 images) | conforme à `03`, `04` et `05` |
| Audience TikTok | `audience-tiktok-*` | conforme à `06` |
| Pastille de pilier | `pilier-a-revoir` | conforme à `03` |
| Épinglage TikTok | `radar-*`, `lecteur-tiktok-refus` | conforme à `07`, plus les trois ajouts ci-dessus |
| Rail du Navigateur | `rail-tiktok-studio` | conforme à `08b` |
| Courbe de rétention | `courbe-retention-*`, `montage-sans-courbe-*` | conforme à `09` et `10` |

- **Réponses simulées :** les états YouTube connecté, en attente et à reconnecter ont été affichés en remplaçant la réponse reçue par la page. Aucun compte Google n'a été utilisé.
- **Thèmes :** le thème clair a été vu pour l'audience, le lien publié, la courbe et l'épinglage.
- **Page de Chromium :** les captures de `after/` montrent l'interface seule. La page du Navigateur vit dans une fenêtre séparée, qui n'apparaît pas sur ces images.
- **Pas de nouvelle animation.** Aucun contrôle existant n'est retiré ni renommé, sauf le raccourci « YouTube », remplacé comme demandé par le lot C1.
- **Non observé :** fenêtre sous 1360 px de large, lecteur d'écran, écran réglé à plus de 100 %, vraies réponses de Google, lecture d'une vidéo TikTok (TikTok limitait son lecteur ce jour-là).
