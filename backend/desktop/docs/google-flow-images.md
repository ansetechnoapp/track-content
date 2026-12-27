# Google Flow : images par les agents dans Track Content

La [règle fournisseur et connexion](../../../memory/agents/03-video-capcut-medias.md#génération-dimages--google-flow-obligatoire) appartient au fichier 03. Le [skill opérationnel](../../../.agents/skills/google-flow-images/SKILL.md) est l’entrée des agents. Le pilotage de cette interface est distinct de l’adaptateur API `sites google-flow/videos.generate`, toujours non implémenté.

## Observation sans génération

```powershell
node native/track-content-desktop/agent-control.mjs browser-ensure https://labs.google/fx/tools/flow --browser-profile Personnel --force
node native/track-content-desktop/agent-control.mjs status
node native/track-content-desktop/agent-control.mjs targets chrome_sites
node native/track-content-desktop/agent-control.mjs flow-inspect <target_id> --browser-profile Personnel --output work/flow-image-observation-001.json
```

`flow-inspect` réutilise la fenêtre et le profil demandés. Il refuse un onglet d’un autre profil et exige un identifiant explicite lorsque plusieurs projets Flow sont ouverts. Il ne crée pas d’onglet. La lecture du DOM visible utilise seulement `Runtime.evaluate`, avec listes et textes bornés; elle exclut cookies, stockage, mots de passe, valeurs de l’éditeur et jetons d’URL, et masque les informations de compte. `--summary` réduit la sortie. `--output` exige un nouveau JSON dans le dépôt et refuse les chemins/symlinks sortants.

La sortie associe fenêtre, profil, `desktop_project_id`, `target_id`, URL Flow nettoyée et contrôles visibles. `home`/`project` signifie page reconnue; `image_mode_verified` et `readiness` qualifient séparément l’éditeur image. L’onglet Images de la galerie ou le seul champ Rechercher ne prouve pas le mode de génération.

| État | Action |
|---|---|
| `browser_unavailable` | Attendre/diagnostiquer le démarrage CEF; une transition de mode n’est pas une déconnexion Google. |
| `manual_handoff`, `login_required`, `human_verification_required` | Suspendre les clics; l’utilisateur termine l’étape dans Track Content. |
| `target_required` | Redécouvrir les onglets du profil et choisir l’identifiant exact. |
| `quota_exhausted`, `payment_required` | Conserver le prompt en attente, sans achat ni relance. |
| `loading`, `unsupported_page` | Résoudre le chargement ou l’évolution d’interface avant soumission. |
| `project`, mode non qualifié | Observer/régler le mode de génération dans la page. |

Après le signal utilisateur « connecté », reprendre explicitement si nécessaire :

```powershell
node native/track-content-desktop/agent-control.mjs browser-mode controlled --session-id <fenêtre>
```

Une réponse `deferred` signifie que CEF doit finir sa fermeture/recréation. Attendre le runtime `running`, la vue attachée et la restauration terminée, puis redécouvrir les cibles. Leurs anciens identifiants expirent. La persistance du profil ne dispense pas de vérifier la page restaurée.

## Génération et reprise

L’aide officielle décrit [génération et édition d’images](https://support.google.com/flow/answer/16729550?hl=en). Les modèles, quotas et commandes se relisent dans l’interface courante. Le 26 octobre 2026, le site connecté expose Agent et génération standard. Les réglages Agent observés comprennent confirmation Toujours/Jamais, ratios, x1 à x4 et modèle; garder la confirmation activée.

1. Ouvrir le projet Flow convenu ou un projet de qualification distinct. Consigner URL/nom et association au projet Track Content; cette association n’est pas automatique.
2. Vérifier mode **Image** ou Agent, modèle, ratio, quantité, références et rôles. Le standard convient à une sortie précise; Agent peut planifier des variantes et demander sa confirmation.
3. Lire l’allocation et le coût affichés avant la génération. Une allocation quotidienne observée n’est pas une promesse permanente de prix. Aucun achat ni mise à niveau n’entre dans ce parcours.
4. Focus sur le textbox de prompt observé, saisie avec `Input.insertText`, relecture, puis clic sur son contrôle de génération unique et activé. Éviter les classes CSS générées et les anciens indices de boutons.
5. Après envoi, vérifier plan/quantité/coût si Agent demande confirmation, puis suivre la tâche de manière bornée. Une réponse textuelle n’est pas un fichier image.
6. Après timeout/déconnexion, inspecter la galerie avant toute relance : l’envoi peut avoir réussi. Une erreur de connexion, quota ou politique s’explique et ne déclenche aucune boucle de clics.

Le CDP public passe par `agent-control.mjs cdp <request.json>`; son format et les entrées sont dans [live-control](agent-first/live-control.md#contrôle-général-du-navigateur). Les propriétés React privées, endpoints internes Google et jetons de session restent hors du contrat.

Les fonctions réutilisables `clickFlowControl` et `fillFlowPrompt` de `agent-control/flow-ui.mjs` utilisent les entrées natives CDP. Le clic exige un libellé unique, visible, activé, non recouvert, et l’URL du projet attendue; un échec après entrée est incertain et n’est jamais retenté automatiquement. La saisie protège le brouillon existant en le comparant à `expectedCurrent`, puis vérifie le prompt inséré sans le soumettre. Les fonctions reçoivent une page déjà sélectionnée dans le bon profil par le contrat natif.

```js
import { withResourceLease } from './tools/resource-scheduler.mjs';
import { findExecutable } from './native/track-content-desktop/agent-control/core.mjs';
import { connectPage } from './native/track-content-desktop/agent-control/cdp.mjs';
import { clickFlowControl, fillFlowPrompt } from './native/track-content-desktop/agent-control/flow-ui.mjs';
// Depuis la racine avec node --input-type=module; variables issues du job vérifié.
await withResourceLease({profile:'light',memoryMiB:128,cpuThreads:1,locks:['sites-browser-automation']}, async () => {
  const page = await connectPage(await findExecutable(), 'chrome_sites', targetId);
  try {
    await fillFlowPrompt(page, {expectedUrl: flowProjectUrl, prompt, expectedCurrent: ''});
    // Relire mode/ratio/quantité/coût, autorisation du travail et absence de tâche en cours.
    await clickFlowControl(page, {expectedUrl: flowProjectUrl, label: observedGenerationLabel});
    // Observer le résultat et consigner le journal avant de libérer le bail.
  } finally { page.close(); }
});
```

Pour les lots, `flow-batch-plan <lot.json>` (ou `flow-batch-plan --from-routing <routing.json>`) prépare un prompt Agent de 1 à 24 images sans lancer le navigateur et conserve `beat_mappings`. Lire [le format et la méthode](../../../.agents/skills/google-flow-images/references/batch-prompts.md). Le lot jusqu’à 24 provient du retour utilisateur du 26 octobre; la limite n’a pas été testée ici. L’aide Google documente les variantes multiples, notamment un exemple de 20 images. Vérifier le nombre de fichiers séparés obtenus, pas seulement la réponse de l’Agent.

## Récupération et preuve

Ouvrir la sortie exacte et observer ses options de téléchargement. `node native/track-content-desktop/agent-control.mjs flow-collect <collect.json>` valide la signature binaire réelle (PNG/JPEG/WebP), les dimensions minimales, l'unicité SHA-256 et le dossier canonique `medias/<folderId>/02_generations/flow_images/`, produit `project/<folderId>/production/flow-jobs/<job_id>.receipt.json` et émet un manifeste `script-visual-agent-import.v1`. La sélection/import directe prend en charge les sources HTTP(S) affichées ainsi que les flux `blob:` de même origine et `data:` que le navigateur peut lire; un flux temporaire non lisible ou une vidéo segmentée exige le téléchargement natif du site. Le navigateur possède des fonctions de suivi et de sélection/import; [Sites et médias](sites-integration.md) décrit leurs reçus. Vérifier leur effet dans la build courante : l’essai connecté du 26 octobre a téléchargé le JPEG dans le dossier Windows Téléchargements, sans produire de reçu d’import Studio. Une vignette ou un téléchargement ne prouve donc pas son association au projet.

Dans l’interface observée, le survol de `flow-image-tile` révèle le titre et les actions. Cliquer le titre ouvre les métadonnées; cliquer le corps de l’image ouvre `/project/<id>/edit/<asset-id>`. Le bouton « Télécharger le contenu multimédia » y propose « 1K Taille d’origine », puis des versions améliorées. L’original 1K a été réellement récupéré et contrôlé. Relire ces contrôles plutôt que supposer qu’ils sont constants.

Conserver un journal par travail : `job_id`, `desktop_project_id` ou `qualification`, `flow_project_url`, profil, prompt, références/hashes, paramètres, dates d’envoi, résultat sélectionné, crédits avant/après quand exposés, fichier, MIME/dimensions/SHA-256, revue et reçu d’import. États utiles : `prepared`, `submitted`, `uncertain`, `completed`, `downloaded`, `imported`, `needs_review`, `blocked_login`, `blocked_quota`, `failed`. Une reprise repart de ce journal et d’une observation neuve.

Le [rapport daté](../../../memory/2026-10-26/google-flow-image-agents.md) distingue connexion, génération, récupération et import réellement exécutés. Les tests du probe qualifient ses refus et son masquage des données; ils ne prouvent pas une génération Google.
