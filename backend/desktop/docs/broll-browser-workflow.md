# Recherche B-roll avec le navigateur intégré

Entrée commune pour les agents : `node native/track-content-desktop/agent-control.mjs broll-catalog`. Les commandes utilisent exclusivement le CEF hébergé par Track Content. Le [contrat live](agent-first/live-control.md) reste l’autorité du pilotage et le [guide médias](../../../memory/agents/10-recherche-medias-broll.md) celle des sources et de la préparation vidéo.

## Parcours court

1. Écrire le besoin visible : sujet, action, cadrage, lumière, orientation, durée utile. Commencer avec deux ou trois mots concrets, généralement en anglais; ajouter une contrainte quand les premiers résultats sont trop larges.
2. Ouvrir une recherche dans le profil **Recherche B-roll**, puis reprendre son `target_id`. Ne pas relancer la recherche pour lire la page une seconde fois.
3. Lire cinq cartes. Si elles suffisent, retenir un ou deux candidats; sinon collecter une série bornée. La collecte élimine les cartes signalées payantes ou sponsorisées avant d’appliquer sa limite.
4. Ouvrir uniquement les fiches présélectionnées. `broll-inspect` relève les métadonnées principales, les URL de fichiers réellement présentes et les commandes de téléchargement visibles.
5. Sauvegarder l’observation et réutiliser ses URL dans le parcours d’acquisition existant. Une vignette ou un poster n’est jamais renvoyé comme aperçu vidéo.

```powershell
$Control = 'C:\Users\kevin\Allproject\track_content\native\track-content-desktop\agent-control.mjs'
node $Control broll-search pixabay 'forest path'
node $Control broll-results pixabay <target_id> --limit 5
node $Control broll-collect pixabay <target_id> --limit 15 --scrolls 3 --output work/research/forest-results.json --summary
node $Control broll-open pixabay <URL-de-fiche-retournée>
node $Control broll-inspect pixabay <nouveau-target_id> --output work/research/forest-detail.json --summary
```

`pnpm run video:broll-browser` est un autre point d’entrée vers le même helper. Les options passent directement après le nom du script avec pnpm 10. Chaque fichier `--output` est nouveau, sous le dépôt; un fichier existant est refusé avant navigation. `--summary` réduit la réponse transmise au modèle tandis que le JSON conserve les informations complètes.

## Apprentissage par site

| Site | Parcours exposé | Observation utile à conserver |
|---|---|---|
| Pixabay | Recherche vidéo, filtre 4K, cartes, fiche et métadonnées `VideoObject` | Les JSON-LD de la fiche peuvent donner auteur, durée et dimensions même si le lecteur CEF ne décode pas le MP4. Les variantes doivent venir du lecteur ou des liens observés. |
| Pexels | Recherche vidéo, orientation et 4K, cartes, fiche | Le parcours peut déclencher une vérification humaine. Conserver l’onglet et le profil, puis reprendre après intervention. Paysage et 4K ont été observés; les autres orientations acceptées restent à qualifier par clic. |
| Mixkit | Formulaire → route `/free-stock-video/discover/<slug>/`, puis éventuelle catégorie canonique | `/search/?s=` n’est pas le bon raccourci. Les aperçus Envato et les cartes Mixkit appartiennent à des sources différentes; conserver le média de la carte retenue. |
| Coverr | Recherche `/s?q=…`, cartes et fiche | Les cartes peuvent mélanger contenus payants et gratuits. Les indices premium sont relevés sur la carte; la collecte saute ceux qui sont identifiés. |
| Openverse | Recherche d’images, y compris routes localisées, cartes et fiche | Les liens d’une même image peuvent contenir `q` et `p`; la collecte les déduplique par page de média. Il s’agit d’images fixes. |

Ces lignes décrivent les capacités du helper et les observations conservées. Elles ne prouvent pas que chaque filtre, chaque variante ou chaque état du site a été éprouvé. Les comptes rendus datés conservent la validation réellement faite. YouTube et Clip.Cafe suivent les procédures de repérage et transcription du guide médias.

## Intervention humaine et reprise

Un CAPTCHA ou une connexion est une étape de collaboration. Prévenir l’utilisateur en indiquant site, onglet et profil. Le logiciel peut passer au mode manuel dans le même profil; le code `BROWSER_MANUAL_HANDOFF` signifie que les lectures CDP attendent la reprise explicite du pilotage. Les agents ne résolvent pas le défi.

Quand le navigateur est déjà en mode contrôlé, `broll-resume <site> <target_id>` relit la page existante sans la recharger. Après un passage manuel, attendre que l’utilisateur confirme sa réussite, puis demander explicitement `browser-mode controlled` : cette transition redémarre actuellement CEF et change les identifiants des onglets. `broll-resume <observation.json>` retrouve alors l’URL enregistrée et se rattache au nouvel identifiant si la correspondance est unique. Si l’onglet a été fermé ou si plusieurs onglets correspondent, la commande l’indique et laisse le choix explicite à l’agent. Revenir au mode contrôlé peut déclencher une nouvelle vérification du site; ne pas enchaîner les bascules de mode.

Pour examiner une autre source pendant une vérification humaine globale, poursuivre le travail local sur les observations et les outils. Attendre que la main soit rendue avant une nouvelle navigation qui modifierait l’onglet visible de l’utilisateur.

## Lecture efficace et limites

- Une opération de collecte utilise une seule connexion CDP vérifiée pour ses lectures et défilements. `--scrolls` accepte 0 à 5 défilements; aucun clic automatique sur une pagination ou un abonnement n’est effectué.
- `loaded_items` décrit les cartes collectées dans le DOM; `in_viewport` indique celles qui sont actuellement à l’écran. L’absence de carte reconnue retourne `no_cards`, sans conclure que le site n’a aucun résultat.
- Les dimensions du JSON-LD sont déclaratives; les dimensions du lecteur sont celles qu’il a décodées. La vérification du fichier acquis reste dans FFprobe. `playback.error` décrit séparément une erreur du lecteur.
- `variants` contient uniquement les URL de médias observées du fournisseur. Les pages recommandées et leurs lecteurs ne doivent pas devenir des variantes du média principal. Les URL avec paramètres secrets sont omises.
- Les observations portent `started_at`, `completed_at` et `elapsed_ms`, avec la base `helper_wall_clock`. Elles permettent de comparer les mêmes étapes; elles ne constituent pas une mesure de durée totale de production ou un classement des sites.

Le script enregistré **video.broll-browser-observe** rend la lecture/collecte/inspection et sa sauvegarde accessibles depuis les Scripts agents, sous le verrou partagé `sites-browser-automation`. La demande de recherche déjà donnée sert à son reçu de conversation; aucune nouvelle autorisation n’est nécessaire pour répéter une observation autorisée.
