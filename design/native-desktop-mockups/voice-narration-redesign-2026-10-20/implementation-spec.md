# Voix — nettoyage et narration

## Statut et périmètre

Refonte visuelle du seul écran natif **Nettoyage voix off**. La disposition et le panneau TTS sont maintenant implémentés dans le propriétaire Rust de l’écran. Le shell Windows/egui, les onglets de travail et le rail de navigation restent ceux de l’application actuelle.

| Élément | Référence |
|---|---|
| Écran et propriétaire | `module:voice` · `native/track-content-desktop/src/app/voice_ui.rs` — `voice_module_screen` |
| Éditeur TTS extrait | `native/track-content-desktop/src/app/voice_tts_editor_ui.rs` — `render_voice_tts_editor` |
| Capture de l’utilisateur | [`baseline-user.png`](baseline-user.png), 1920 × 1032, capture jointe à la demande |
| Capture live du build ouvert | [`baseline-live-egui.png`](baseline-live-egui.png), 1920 × 1028, `egui_framebuffer` via `agent-control snapshot` |
| Build capturé | `native/track-content-desktop/target/debug/track-content-desktop.exe`, SHA-256 `69451E14F4CC23FA9EDD9448EA99D3B74FFD1B7AC53654FFBCF800614C3C995B`; processus Desktop PID 22836 |
| État visible | `projectId : projet-3f424433-6d23-4ac7-8b78-56d34be295d7`, `draftId : aucune liaison`; narration complète `v1.mp3`, Vivienne, 61.92 s, décision en attente; trois décisions synchronisées repliées; aucune prise locale ni texte d’audition |
| Image proposée | [`proposal-voice-workbench.png`](proposal-voice-workbench.png) · source vectorielle [`proposal-voice-workbench.svg`](proposal-voice-workbench.svg) |

La capture live a été prise pendant `Lecture des demandes partagées…` et sa position de défilement coupe le haut du titre. La capture jointe montre le même module, le même `projectId`, le même brouillon non lié et le même résultat en attente après chargement du registre, avec le haut de page visible. La différence est documentée comme un état de chargement et de défilement, pas comme une divergence de code. Les deux captures ont été comparées au code courant; aucun clic sur les décisions, aucune écoute audio, génération TTS ou opération de nettoyage n’a été effectué.

## Comparaison code–capture

- `voice_module_screen` correspond au titre, au texte d’introduction, à la carte **Contexte Desktop** et à **Changer le projet actif…**.
- `render_voice_review_center` correspond à **À écouter et valider**, **Actualiser**, au texte du registre partagé, à la narration Vivienne en attente, à **Écouter dans Desktop**, à l’avertissement de repères temporels, à **Valider ce choix**, **Écarter ce choix** et à **Décisions synchronisées (3)**. Le spinner et **Lecture des demandes partagées…** sont conditionnels au chargement; ils apparaissent dans la capture live, pas dans la capture jointe après chargement.
- `render_voice_polish_import` correspond à l’état vide **Aucun enregistrement sélectionné.**; **Choisir un fichier audio…** est actif, tandis que **Choisir le dossier de sortie…** et **Préparer le nettoyage local** sont désactivés sans source choisie.
- La section Edge TTS visible dans les captures montre l’étape **Audition courte**, la case batch décochée, le libellé **Texte d’audition représentatif** et un texte vide. Les sélecteurs, valeurs, réglages numériques et boutons de génération sont sous la ligne de flottaison dans les captures; leur présence et leurs états sont vérifiés dans le code, pas déduits des pixels.
- `VOICE_TTS_DEFAULT_VOICE`, `voice_tts_default_settings` et `voice_tts_profile_settings` confirment l’état par défaut de l’aperçu: `auto`, `female`, `natural`, Cadence `2 %`, Tonalité `0 Hz`, Volume `0 %`, Graves `0 dB`, Présence `0 dB`, Brillance `0 dB`. Le compteur initial `0 / 1 500 caractères · 0 mots` et les deux boutons TTS désactivés découlent du texte vide observé et des gardes du code. Une demande locale précédente peut charger ses propres réglages; ce cas n’est pas visible dans la capture.

Cette comparaison prouve le rendu du framebuffer egui de ce build et l’état cité. Elle ne prouve pas un parcours d’écoute, une décision persistée, un lancement Edge TTS, la connexion au lecteur externe, la mise à l’échelle DPI ni le mode sombre.

## Direction artistique et hiérarchie

Le rendu conserve le shell sombre et le canevas clair sauge du build, avec texte plus contrasté, des titres de carte plus lisibles et une grille qui distingue la revue d’une sortie déjà créée, le nettoyage d’une prise importée et la préparation TTS. Le vert sert aux sélections et à l’action de validation; l’ambre reste réservé à l’attente et à l’avertissement temporel. Les cartes blanches ont un contour discret, un rayon modéré et des marges régulières. Pas de waveform, de lecteur intégré, de glisser-déposer, de fichier d’exemple, de métrique ni de nouvelle action.

À 1920 × 1032, l’ordre proposé est:

1. Titre et description à gauche; contexte Desktop compact à droite.
2. Revue partagée pleine largeur. Le choix à valider reçoit le contraste principal; le nom, le statut, le MP3, sa durée, l’action d’écoute, l’avertissement et les deux décisions restent groupés.
3. **Décisions synchronisées (3)** conserve son état replié.
4. Deux zones de travail: nettoyage importé à gauche, narration Edge TTS à droite. La mise en page utilise l’espace horizontal pour rendre les réglages TTS visibles sans réduire les contrôles à des icônes.
5. Les raccourcis du module, les résultats, l’écoute et l’approbation d’une audition, l’historique/comparatif, la narration enregistrée, la synchronisation CapCut et les artefacts restent plus bas dans la page défilante selon les conditions déjà définies par le code; ils ne sont pas supprimés parce qu’ils sont hors de la capture.

La proposition illustre le thème clair observé. Le thème sombre pris en charge par `ui_theme::configure` n’a pas été capturé ni validé dans cette maquette. Sous 1280 points de largeur, recommandation responsive: empiler d’abord le nettoyage puis l’éditeur TTS, en gardant le contexte et le statut de revue accessibles.

## Correspondance exacte des contrôles

| Zone | Libellé / valeur dans la proposition | Action et garde existantes |
|---|---|---|
| Contexte | `projectId`, `draftId`, `Changer le projet actif…` | Le bouton ouvre **Projets**. Les identifiants restent ceux du contexte courant. |
| Revue partagée | `Actualiser` | Relance la lecture du registre partagé; le spinner et son libellé sont conditionnels. |
| Revue partagée | `Écouter dans Desktop` | Ouvre l’artefact audio associé avec son lecteur Desktop. Ce contrôle ne prétend pas intégrer un lecteur ou une waveform dans la page. |
| Revue partagée | `Valider ce choix`, `Écarter ce choix` | Écrit la décision `approved` ou `rejected` dans le registre partagé; les boutons sont bloqués pendant l’écriture. Le statut d’attente n’est pas considéré comme une approbation. |
| Revue partagée | `Décisions synchronisées (3)` | Accordéon replié; les entrées reflètent les décisions persistées et leurs états réels. |
| Nettoyage importé | `Choisir un fichier audio…` | Ouvre le sélecteur pour WAV, FLAC, MP3, M4A, AAC, OGG, OPUS ou WMA; la source n’est pas remplacée. |
| Nettoyage importé | `Choisir le dossier de sortie…` | Désactivé tant qu’une prise locale valide n’est pas sélectionnée. |
| Nettoyage importé | `Préparer le nettoyage local` | Désactivé tant que source, destination et rapport libre ne satisfont pas les gardes; prépare ensuite l’action enregistrée existante. |
| Étape TTS | `Audition courte`, `Narration complète` | Change la limite de texte (1 500 / 20 000 caractères), le libellé, l’aide et l’espace réservé. Le texte saisi est conservé. |
| Batch | `Comparer les quatre profils en une seule audition batch` | Visible seulement en audition courte; les profils sont traités séquentiellement. En batch, les réglages par profil remplacent le sélecteur de profil. |
| Texte | `Texte d’audition représentatif`, espace réservé existant et compteur | Le texte reste local dans la demande Desktop; vide dans l’état illustré. |
| Sélecteurs | `Langue` `auto`, `Voix` `female`, `Profil` `natural` | Options et visibilité du profil restent celles du code. Le profil n’est pas affiché en batch; Henri n’est proposé que pour `auto` ou `fr`. |
| Réglages | `Cadence · 2 %`, `Tonalité · 0 Hz`, `Volume · 0 %`, `Graves · 0 dB`, `Présence · 0 dB`, `Brillance · 0 dB` | Conservent leurs contrôles numériques `DragValue` et leurs bornes; l’image ne les transforme pas en sliders. |
| Actions TTS | `Préparer l’audition et le précontrôle`, `Passer à la génération Edge TTS >` | Dans l’état vide illustré, les deux sont désactivés. La génération reste soumise au précontrôle et à l’approbation d’une audition correspondant à la même voix, langue, profil et réglages. |

Le texte d’avertissement est repris verbatim de l’état joint: `189 repères mot par mot pour 191 mots selon l’audit canonique. Le compteur de mots du service Edge TTS (192) diffère de l’audit canonique (191); l’empreinte, le nombre de caractères et les paragraphes correspondent exactement au texte source. Ne pas utiliser le SRT provisoire dans le montage.`

## Chorégraphie de mouvement — implémentation partielle

Les mouvements restent courts et déclenchés par un changement utile. L’étape TTS utilise maintenant un filet d’accent qui glisse sous le choix actif en 160 ms avec `quadratic_out`; les libellés et contrôles changent immédiatement, sans bloquer la saisie. Les deux autres mouvements restent des propositions et ne sont pas inclus dans le code courant.

| Déclencheur | Élément / intention | Timing et easing | État final |
|---|---|---|---|
| Choix d’`Audition courte` ou `Narration complète` — implémenté | Un filet d’accent se déplace sous le choix actif. Les libellés et contrôles changent tout de suite; le texte saisi reste conservé par le code existant. | 160 ms, `quadratic_out`. | Nouvelle étape mise en évidence sans délai sur la saisie. |
| Début du rafraîchissement de la revue — proposé | Le spinner et `Lecture des demandes partagées…` apparaissent dans la zone de revue; le libellé reste immédiatement lisible. | 120 ms d’opacité, ease-out; spinner selon son rythme existant. | Indication de chargement visible, bouton `Actualiser` toujours accessible selon l’état courant. |
| Réponse réussie à `Valider ce choix` ou `Écarter ce choix` — proposé | La bordure de l’élément change de ton puis sa hauteur se réduit pendant qu’il rejoint la liste des décisions; ne lancer qu’après l’accusé de réception du registre. | 180 ms, ease-out. | Élément retiré des demandes en attente; décision visible dans `Décisions synchronisées`. En cas d’erreur, garder la demande et présenter l’erreur sans repli animé. |

## Revue de l’image générée

`explorations/imagegen-concept-v1.png` est conservée comme exploration rejetée, pas comme référence d’implémentation: elle introduisait une zone pointillée évoquant le glisser-déposer, remplaçait les `DragValue` par des sliders, omettait les valeurs initiales des sélecteurs et ne montrait pas les boutons TTS désactivés. Elle sert uniquement de piste de style; le [prompt exact](explorations/imagegen-prompt.md) a été envoyé à l’outil intégré ImageGen. La proposition finale [`proposal-voice-workbench.svg`](proposal-voice-workbench.svg) a été composée de façon déterministe puis inspectée en PNG: les libellés, états, valeur de durée, texte d’avertissement, contrôles et valeurs correspondent au code et aux captures. La seule différence assumée est la nouvelle hiérarchie et la nouvelle disposition.

## Limites restantes

- Le constructeur officiel `Build-AgentUpdate.mjs --diagnostics` n’a pas pu publier un bundle : la compilation fraîche du 20 octobre échoue avec 32 erreurs réparties dans d’autres modules du worktree, notamment `app_state.rs`, `capcut_ui.rs`, `capture_ui.rs`, `media_ui.rs`, `run_state.rs` et `speech_ui.rs`. Elle ne signale aucune erreur dans `voice_ui.rs` ni `voice_tts_editor_ui.rs`.
- Sans bundle compilé, aucune capture post-build ni revue visuelle du rendu implémenté n’est disponible. `agent-control status` renvoie maintenant `running: false`; l’exécutable debug existant garde l’empreinte baseline `69451E14F4CC23FA9EDD9448EA99D3B74FFD1B7AC53654FFBCF800614C3C995B`.
- Le code courant inclut aussi une carte **Créer deux versions de ma voix**, avec le nettoyage sans changement de timbre sous un accordéon avancé; cette fonctionnalité est décrite dans [`voice-profiles-2026-10-20`](../voice-profiles-2026-10-20/README.md) et n’apparaissait pas dans la capture de référence de cette maquette.
- Le thème sombre, le focus clavier et les interactions restent à revoir après compilation et capture natives. Aucun test automatisé n’a été lancé.
