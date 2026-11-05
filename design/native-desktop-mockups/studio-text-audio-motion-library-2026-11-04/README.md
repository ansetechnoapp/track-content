# Bibliothèque de mises en scène typographiques — 5 novembre 2026

**Statut : première tranche intégrée et compilée; l’application réelle et l’export restent à qualifier.** Le but est de rendre des modèles de motion design textuel exécutables, prévisualisables et partagés entre l’interface Desktop et les agents LLM. Le JSON décrit les modèles et leurs paramètres; le Markdown explique la méthode, les choix et les limites.

## Maquette de référence

- [Maquette large V2, 1920 × 1028](mockup/proposal-v2-wide-1920x1028.png)
- [Générateur déterministe V2](render_mockup_v2.py)
- [Capture live de référence, 1920 × 1028](baseline/live-text-audio-1920x1028.png)
- Empreinte de la capture live : SHA-256 `b6710faa5d5e3941fdf6548ebf077dfa7af33973165dc914219db1e66c152903`.
- L’exploration V1 est conservée dans [proposal-v1-historical.md](proposal-v1-historical.md) et ses PNG ne sont pas écrasés.

## État observé et comparaison code/capture

La capture live a été prise dans le Studio ouvert sur le projet **Expérience avec une bouteille Mirinda**, sous-vue **Texte & audio**, composition **Exercice Texte et audio - Mirinda**, à 1920 × 1028. Elle montre le script, l’onglet **Bibliothèque**, le lecteur partagé, l’Inspecteur et la partition temporelle. Le texte graphique est absent de la timeline et le lecteur est noir dans cette capture.

Le code propriétaire, [editing_studio_text_audio_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_text_audio_ui.rs), confirme l’état observé : le panneau gauche propose aujourd’hui **SCRIPT SOURCE** et **Bibliothèque**; ce dernier ouvre les médias du projet. Le centre est le lecteur partagé; l’Inspecteur conserve ses sections **Système créatif**, **Compréhension**, **Texte & mouvement**, **Son** et **Revue**; la partition garde les lignes **Passages**, narration, sous-titres, texte graphique, voix, musique et effets sonores. Le contrôle **Texte & mouvement** retouche un clip existant et ne constitue pas un catalogue de modèles.

La V2 reprend ce shell sans le panneau global **PROJETS** qui figurait à tort dans la maquette précédente. Elle ajoute **Mises en scène** entre **SCRIPT SOURCE** et **Bibliothèque**, trois cartes, une cible de passage ou un texte indépendant, des réglages propres au modèle et deux actions distinctes. Le lecteur illustratif est signalé comme image fixe; il ne prouve aucun rendu animé. La maquette est une proposition d’interface, pas une capture du build.

Les captures post-build montrent la bibliothèque intégrée dans le binaire de diagnostic : [grand format, 1920 × 1028](postbuild-final3-2026-11-05/wide/editing-studio-text-audio.png) et [compact, 980 × 780](postbuild-final3-2026-11-05/compact/editing-studio-text-audio-compact.png). En compact, les trois cartes tiennent sur une rangée; en grand format, elles restent empilées pour conserver leur lisibilité dans le panneau étroit. Ces captures synthétiques vérifient la disposition, pas le rendu animé : le lecteur central est noir dans le banc de diagnostic.

## Spécification de la première tranche

### Modèles inclus

1. **Mot cinétique 2D** — un texte explicitement choisi; entrée courte, accent d’échelle/position, maintien lisible et sortie douce.
2. **Carte encadrée** — un titre dans un fond et un cadre, révélés avec une entrée courte puis retirés ensemble.
3. **Liste séquencée** — une ligne par élément fourni explicitement; apparition décalée et maintien. Le modèle ne découpe pas automatiquement une phrase en liste.

Les trois modèles produisent des `TextClip`, `TextTreatment` et `TextAnimation` modifiables. Les modèles de profondeur 3D et d’annotation sur sujet filmé restent hors de cette première tranche : leur rendu n’a pas encore été qualifié.

### Parcours

1. L’agent ou l’utilisateur choisit un passage réel.
2. Il choisit un modèle et renseigne uniquement les paramètres propres à ce modèle.
3. **Prévisualiser dans le lecteur partagé** construit une composition temporaire, sans enregistrer la timeline.
4. **Appliquer ce modèle** développe les éléments typés dans la timeline, en une opération atomique annulable.
5. Les textes, traitements et animations peuvent ensuite être retouchés via les contrôles existants.

Un passage reste facultatif : pour un titre indépendant, l’utilisateur fournit le texte, le départ et la durée. Avec un passage, le départ et la durée sont bornés par ses repères. Les lignes de liste viennent d’entrées explicites. Le modèle ne crée ni sous-titres ni narration.

### Contrat des données

- Le catalogue JSON v2 est la source de vérité machine pour identifiants, noms, intentions, contraintes de rendu et paramètres. Chaque modèle expose un `input_schema` JSON Schema 2020-12 consommable par les agents.
- Le guide Markdown explique aux agents comment choisir, adapter et juger un modèle; il porte la direction créative, pas un second schéma de données.
- Une seule opération typée `apply_motion_template` appelle le résolveur partagé Rust. L’UI affiche des contrôles adaptés au modèle; CLI et UI ne recopient pas les recettes.
- Les opérations UI passent par le mécanisme existant d’annulation, de révision et de sauvegarde atomique.
- Les capacités de moteur sont déclarées avec prudence. La prévisualisation Pixi et l’export HyperFrames doivent être qualifiés séparément; le catalogue n’annonce pas de 3D prête à exporter. Un texte indépendant exige un départ et une durée explicites; une reformulation liée à un passage désactive son accent par token tant que le texte diffère de la source.

### Critères de revue

- Le passage source reste intact et aucun clip n’est écrit lors de la simple prévisualisation.
- L’application ajoute un clip pour le mot ou la carte, et un clip par ligne pour la liste; chaque entrée garde ses propres minutages et identifiants.
- Les animations sont réellement visibles à plusieurs temps, pas seulement sur une image fixe.
- L’application est annulable en une fois; une erreur n’enregistre qu’une partie du modèle.
- L’agent reçoit exactement le même catalogue JSON et guide Markdown que l’interface.
- La capture post-build compare les libellés, la hiérarchie, le lecteur, les états vide/sélectionné et le panneau compact à cette maquette.

## Validation et limites

La V2 a été comparée à la capture live et au code. Les libellés et états du shell préexistant sont conservés; **Mises en scène**, les cartes, leurs paramètres et leurs actions utilisent maintenant le catalogue partagé. Le build de diagnostic a réussi avec `cargo build --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop-agent-update --features gui-diagnostics`; il signale quatre avertissements préexistants dans d’autres modules. Le CLI expose le catalogue v2 et ses trois schémas.

Les captures ont été prises sur une fixture synthétique isolée; le manifeste confirme que sa révision n’a pas changé. Les actions **Prévisualiser**, **Appliquer**, l’annulation réelle, les conflits de révision et l’export de production restent à qualifier par interaction dans le Studio. Le lecteur noir des captures de diagnostic ne constitue pas une preuve de mouvement.

