# Panneau source Audacity du parcours voix : message contesté, présentation refondue (2026-09-19)

## Contexte

Sur `/tools?tool=voice`, parcours « Utiliser un projet Audacity », l'utilisateur a contesté
l'apparence du panneau et le message « Aucune prise traitée. Enregistre dans Audacity, la
surveillance déclenchera le pipeline automatiquement. », en demandant : ce message est-il
normal, que fait réellement le backend, et comment l'utilisateur doit-il travailler ?

## Faits observés

- Le message était **vrai** : `AudacitySourcePanel` lit `useAudioPipelineStatusQuery`
  (`/api/audio-pipeline/status?projectId=…`) et n'affiche « Aucune prise traitée » que si
  `status.runs[0]` n'existe pas pour ce projet. Aucune prise n'avait été traitée.
- Le backend attendu est le service local 8789 (`pnpm speech:server`,
  `tools/speech-removal-server.mjs`). Le code source contient bien les routes Audacity
  (`/api/audacity/health`, `/api/audio-pipeline/status`, etc.).
- **Incident constaté au passage** : l'instance 8789 réellement en écoute (PID 51368) répond
  « Route vidéo introuvable. » à ces routes. L'instance a donc été démarrée depuis une version
  antérieure du fichier (avant le chantier du 17 septembre). Tant qu'elle n'est pas redémarrée,
  le panneau Audacity et le cockpit audio restent vides côté interface.
- La présentation d'origine empilait trois notes minuscules (`ccs-field-note`) sous l'en-tête,
  mélangeait projet Studio, liaison CapCut et surveillance, et affichait l'état brut backend
  (`latestRun.state` en anglais) sans actions utilisables.

## Cause confirmée

- Le panneau était fonctionnellement correct mais informatif sans être actionnable : il
  n'expliquait pas que la liaison .aup3 se fait dans le cockpit audio, ne montrait ni l'état
  lisible du pipeline, ni le résultat de l'écriture CapCut, ni de raccourci vers le cockpit.
- Le problème « affichage ≠ backend » venait du service 8789 périmé en mémoire, pas du code.

## Résolution appliquée

- `AudacitySourcePanel` refondu en deux blocs d'état clairs : « Projet surveillé » (titre,
  version Audacity, piste, chemin, bouton « Lier le projet .aup3 dans le cockpit audio » si
  aucune surveillance) et « Dernière prise traitée » (durée, piste, état traduit via
  `AUDIO_PIPELINE_STATE_LABELS`, identifiant de prise, chargement de la variante prête dans le
  nettoyage, raccourci « Comparer les 3 variantes dans le cockpit audio », mention « ✓ Écrite
  dans CapCut » avec date quand l'état est `verified`).
- En-tête recentré : la carte dit désormais explicitement que la liaison, la validation humaine
  et l'écriture CapCut restent dans le cockpit audio.
- Nouvelle prop `onOpenAudioCockpit` : le shell `/tools` passe `navigate({ environment: "tools",
  tool: "audio" })`, le raccourci navigue réellement vers `/tools?tool=audio`.
- Les libellés d'état ne sont plus des chaînes en dur : ils viennent du domaine partagé
  (`app/domain/audacity-pipeline.ts`), donc ce qui est affiché est ce que le backend a réellement.
- Erreur de transfert affichée en style d'alerte réel (`ccs-tts-message is-error`), pas neutre.
- Styles dédiés `ccs-audacity-source-*` (thème clair + sombre), grille 2 colonnes empilable.
- Contrat `tests/audacity-pipeline-contract.test.mjs` réaligné sur la nouvelle phrase de
  garantie (même règle de validation humaine, formulation mise à jour).

## Prévention à conserver

- Toute mention d'état dans l'interface doit venir des libellés du domaine, jamais de l'état
  brut backend ni d'une chaîne dupliquée.
- Un panneau « source » doit montrer la prochaine action réelle de l'utilisateur (lien vers
  l'outil où elle se fait), pas seulement décrire le backend.
- Si une route locale répond « Route vidéo introuvable. » alors qu'elle existe dans le code,
  suspecter en premier une instance 8789 démarrée avant les derniers changements : redémarrer
  `pnpm speech:server` avant de déboguer l'interface.

## Validation réalisée

- `pnpm run typecheck` : OK.
- ESLint ciblé (`voice-polish-panel.tsx`, `unified-studio-shell.tsx`) : 0 erreur.
- Contrats : `audacity-pipeline-contract` 5/5, `audacity-pipeline` 15/15,
  `tools-cockpit-contract` 6/6, `voice-flow-contract` 6/6.
- Diagnostic réel : `curl http://127.0.0.1:8789/api/audacity/health` → « Route vidéo
  introuvable. » confirmant l'instance périmée ; redémarrage du service restant à faire côté
  utilisateur.
