//! Source-derived parity inventory for `/tools` and the native migration.
//!
//! The web-facing fields are an implementation inventory, not a claim that
//! the native module already executes those workflows. `native_status` stays
//! explicit until a native adapter and its validations are complete.

use std::sync::OnceLock;

#[derive(Clone, Copy, Debug)]
pub struct ToolModule {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
    pub source_route: &'static str,
    pub source_component: &'static str,
    pub requires_project: bool,
    pub settings: &'static [&'static str],
    pub preflight: &'static [&'static str],
    pub actions: &'static [&'static str],
    pub outputs: &'static [&'static str],
    pub history_and_errors: &'static [&'static str],
    pub engine: &'static str,
    pub native_status: &'static str,
}

macro_rules! module {
    ($id:literal, $title:literal, $category:literal, $summary:literal, $route:literal, $component:literal, $project:literal,
     [$($settings:literal),+ $(,)?], [$($preflight:literal),+ $(,)?], [$($actions:literal),+ $(,)?],
     [$($outputs:literal),+ $(,)?], [$($history:literal),+ $(,)?], $engine:literal) => {
        module!($id, $title, $category, $summary, $route, $component, $project,
            [$($settings),+], [$($preflight),+], [$($actions),+], [$($outputs),+], [$($history),+], $engine,
            "inventaire seulement — adaptateur et validations natifs à réaliser")
    };
    ($id:literal, $title:literal, $category:literal, $summary:literal, $route:literal, $component:literal, $project:literal,
     [$($settings:literal),+ $(,)?], [$($preflight:literal),+ $(,)?], [$($actions:literal),+ $(,)?],
     [$($outputs:literal),+ $(,)?], [$($history:literal),+ $(,)?], $engine:literal, $status:literal) => {
        ToolModule {
            id: $id, title: $title, category: $category, summary: $summary,
            source_route: $route, source_component: $component, requires_project: $project,
            settings: &[$($settings),+], preflight: &[$($preflight),+], actions: &[$($actions),+],
            outputs: &[$($outputs),+], history_and_errors: &[$($history),+], engine: $engine,
            native_status: $status,
        }
    };
}

pub const MODULES: &[ToolModule] = &[
    module!(
        "speech",
        "Paroles et transcription",
        "Analyse",
        "Choisir une source vidéo du brouillon CapCut lié, analyser les paroles, relire les segments et séparer les plages retenues sur une copie CapCut vérifiée.",
        "/tools?tool=speech",
        "app/components/capcut-speech-studio.tsx",
        true,
        [
            "Vidéo explicitement sélectionnée dans le projet CapCut lié (mediaId)",
            "Sensibilité prudent/normal/agressif",
            "Conserver les segments ambigus",
            "Fusionner les silences courts",
            "Importer un rapport JSON existant",
            "Éditer les bornes, le texte et la décision de chaque segment",
            "Consulter le contexte visuel associé à chaque segment"
        ],
        [
            "Liaison projectId/draftId active et unique",
            "Titres Desktop/Studio/CapCut exactement identiques",
            "Précontrôle CapCut réussi, espace du volume pour une copie complète, CapCut fermé et timeline source vérifiée inchangée",
            "Révision courante contrôlée avant d’attacher un résultat",
            "Whisper et FFmpeg disponibles; assistants optionnels signalés",
            "Média vidéo toujours présent et lisible dans le brouillon",
            "Source bornée à 250 Mio et destination avec réserve vérifiée",
            "Scheduler partagé réserve RAM/CPU et verrous avant l’inférence",
            "Segments uniques, ordonnés, sans chevauchement et dans la durée; SHA-256 contrôlé"
        ],
        [
            "Choisir uniquement une vidéo du projet CapCut lié",
            "Afficher une image de contexte à l’instant du segment sélectionné, sans écrire dans CapCut",
            "Régler la sensibilité et la fusion des silences",
            "Analyser les paroles et garder une copie source vérifiable",
            "Relire et corriger les bornes, le texte et la décision de chaque segment",
            "Précontrôler les segments",
            "Copier ou enregistrer le rapport de revue et le plan Markdown",
            "Copier ou calculer en CLI un plan de séparation visuelle en lecture seule",
            "Créer une copie au titre Studio exact, appliquer trois pistes sur la copie puis remplacer la liaison sous confirmation Desktop",
            "Consulter les artefacts liés au projet"
        ],
        [
            "Rapport JSON d’analyse et copie Desktop de la source vérifiée",
            "Rapport JSON des décisions et plages à retirer",
            "Plan Markdown de revue",
            "Plan JSON des plages classées pour séparation en trois pistes, sans écriture CapCut",
            "Copie CapCut séparée avec sauvegarde, SHA-256 et rapport détaillé",
            "Opération et artefacts SQLite consultables"
        ],
        [
            "Contrôle du moteur local et de l’espace avant analyse",
            "Confirmation Desktop et bail RAM/CPU partagé",
            "État d’enregistrement et erreurs de révision/source visibles",
            "Plan de séparation bloqué si le contexte visuel manque; la CLI revalide la liaison, la révision et SHA-256",
            "L’écriture des trois pistes ne touche que la copie; le brouillon source est vérifié intact avant le remplacement atomique de la liaison"
        ],
        "Moteur local whisper.cpp/FFmpeg réutilisé derrière des commandes allowlistées; revue et résultats SQLite natifs",
        "Adaptateur natif partiel : inventaire, aperçu d’une image de contexte à un repère de segment avec FFmpeg sous bail léger, analyse locale approuvée, revue avec contexte visuel et plan CLI en lecture seule; la GUI crée maintenant une copie au titre exact, précontrôle puis applique trois pistes sur celle-ci sous scheduler/verrou CapCut fermé, contrôle les miroirs source, et remplace la liaison avec décision SQLite et rapport hashé; validation fixture et paquet courant requise avant d’évaluer cette action comme opérationnellement vérifiée"
    ),
    module!(
        "captures",
        "Capture vidéo source",
        "Analyse",
        "Analyser une vidéo du brouillon CapCut lié, produire des planches de repères et un brief éditorial.",
        "/tools?tool=captures",
        "app/components/video-capture.tsx",
        true,
        [
            "Sélection explicite d’un média vidéo du brouillon CapCut lié",
            "Mode repères réguliers ou changements de scène",
            "Intervalle 0,1–300 s par pas de 0,5 s",
            "Densité 4, 6 ou 9 captures par planche"
        ],
        [
            "Titre Studio/CapCut exact et liaison persistante unique",
            "Fichier CapCut ordinaire inférieur à 250 Mio",
            "Stocks CapCut XOR décodés en temporaire sans modifier la source",
            "Dossier Desktop et espace libre contrôlés",
            "FFmpeg et métadonnées vérifiés avant l’extraction",
            "Budget et verrou de rendu réservés"
        ],
        [
            "Actualiser les vidéos du brouillon lié",
            "Choisir intervalle régulier ou changements de scène",
            "Régler les captures 4/6/9",
            "Créer les planches",
            "Copier le brief et la timeline",
            "Prévisualiser et consulter les fichiers"
        ],
        [
            "Planches JPEG prévisualisables",
            "Timeline et brief éditorial copiables",
            "Rapport local JSON et cache par empreinte"
        ],
        [
            "Progression, annulation, journaux et erreurs du script",
            "Historique filtrable des exécutions et résultat consultable",
            "Artefact rapport lié au projectId quand un projet natif est actif"
        ],
        "Adaptateur natif FFmpeg via le service de planches et le registre fermé; les sources viennent de la liaison persistante et l’opération et l’artefact SQLite sont liés au projectId",
        "Portage natif partiel : sélection explicite des vidéos CapCut liées, décodage des stocks, rendu, consultation, opération et artefact projet; lecture réelle d’un brouillon et installateur restent à valider"
    ),
    module!(
        "voice",
        "Nettoyage voix off",
        "Audio",
        "Générer ou importer une voix, la nettoyer et préparer ses variantes.",
        "/tools?tool=voice",
        "app/components/voice-polish-panel.tsx",
        true,
        [
            "Nettoyage autonome d’un enregistrement importé, sans demande TTS",
            "WAV de sortie et rapport JSON choisis dans un dossier local sans remplacement",
            "Source voix générée/enregistrée",
            "Cadence normale/calme/rapide",
            "Hum auto/off/50/60 Hz",
            "Déclipping",
            "Audition courte ≤1 500 caractères: ouverture puis passage avec chiffre",
            "Narration complète ≤20 000 caractères après validation de l’audition",
            "Voix male/female/henri, langue auto/fr/en/es/it/de/pt",
            "Profil TTS naturel/chaud/clair/dynamique et réglages rate/pitch/volume/bass/presence/brilliance",
            "Index des mots et décalage CapCut"
        ],
        [
            "Service Edge TTS prêt et version compatible",
            "Fichier audio décodable si importé",
            "Projet/draft explicite avant synchronisation CapCut"
        ],
        [
            "Précontrôler Edge TTS sans transmettre le texte",
            "Générer une audition, l’ouvrir et confirmer l’écoute",
            "Après validation, générer une narration complète",
            "Importer une prise locale, précontrôler le nettoyage puis ouvrir/copier WAV et rapport",
            "Nettoyer/pré-écouter",
            "Comparer, lire et télécharger l’audio et les sous-titres",
            "Précontrôler la synchronisation puis ajouter voix et mots au brouillon CapCut lié après confirmation Desktop"
        ],
        [
            "Fichiers audio et sous-titres",
            "Cues/timeline mot à mot",
            "Rapport de traitement",
            "Rapport d’écriture append-only et sauvegarde vérifiée du brouillon courant"
        ],
        [
            "État Edge TTS, erreurs de traitement, génération et export affichés",
            "Statut du pipeline audio consultable"
        ],
        "Edge TTS, Python, FFmpeg et pipeline audio local",
        "Adaptateur natif partiel : nettoyage d’un enregistrement importé accessible sans demande TTS, WAV et rapport proposés dans Desktop avec chemins libres et résultats ouvrables/copiables; moteur à publication sans remplacement même en cas de collision tardive; audition courte requise puis validation liée au projet/voix/réglages; narration Edge TTS confirmée par Desktop avec bail partagé, MP3/SRT/rapport inscrit dans SQLite; synchronisation mot à mot append-only dans le brouillon courant avec titre exact, miroirs, sauvegarde/restauration et approbation Desktop; traitements et interface installée restent à valider"
    ),
    module!(
        "audio",
        "Pipeline audio Audacity",
        "Audio",
        "Lier un projet Audacity, suivre ses variantes et les valider avant CapCut.",
        "/tools?tool=audio",
        "app/components/audio-pipeline-workspace.tsx",
        true,
        [
            "Projet Audacity détecté",
            "Piste audio sélectionnée",
            "Surveillance du projet lié"
        ],
        [
            "Audacity disponible",
            "Préflight du chemin, empreinte, version et piste",
            "Titre exact du projet Studio pour la liaison",
            "DraftId CapCut actuellement lié",
            "Choix explicite de la variante et approbation séparée audio/transcription"
        ],
        [
            "Actualiser les projets et pistes",
            "Lier et surveiller le projet",
            "Lister les fichiers d’un run",
            "Valider une variante et/ou sa transcription",
            "Précontrôler puis écrire la variante approuvée dans CapCut"
        ],
        [
            "Prise source, trois variantes et rapports",
            "Transcription, SRT et cues",
            "Manifeste avec empreintes",
            "Décisions Desktop journalisées",
            "Piste CapCut ajoutée avec sauvegarde et rapport"
        ],
        [
            "État du run en direct",
            "Erreurs de liaison, de validation et d’écriture affichées",
            "Runs et variantes précédents consultables"
        ],
        "Audacity et scripts du pipeline audio",
        "Adaptateur natif partiel : santé, inventaire, liaison et surveillance Audacity; ouverture/copie/enregistrement des sorties après contrôle de taille et SHA-256; opérations et artefacts inscrits dans SQLite; approbation Desktop d’une variante/transcription; préflight exact et écriture append-only CapCut sauvegardée/restaurée. Écoute comparative intégrée, reprise d’un run interrompu, essai sur copie réelle et installateur complet restent à valider"
    ),
    module!(
        "capcut",
        "Transitions CapCut",
        "CapCut",
        "Auditer les raccords, appliquer ou retirer les transitions et vérifier les miroirs.",
        "/tools?tool=capcut",
        "app/components/capcut-control-room.tsx",
        true,
        [
            "Brouillon CapCut lié ou sélectionné",
            "Template de transitions",
            "Transition choisie",
            "Nom et étapes d’un template personnalisé",
            "Notes par raccord",
            "Raccord sélectionné dans l’inspecteur"
        ],
        [
            "CapCut fermé pour écriture",
            "Brouillon et miroirs lisibles",
            "Sauvegarde disponible avant changement",
            "Garde de retrait confirmée"
        ],
        [
            "Actualiser et auditer",
            "Inspecter chaque raccord",
            "Appliquer et vérifier les transitions",
            "Retirer toutes les transitions avec confirmation",
            "Restaurer la dernière sauvegarde",
            "Consulter l’activité"
        ],
        [
            "Audit et aperçus de timeline",
            "Rapport d’application/retrait",
            "Sauvegarde et vérification des miroirs"
        ],
        [
            "Historique complet d’activité",
            "Notes de raccord",
            "Erreurs d’audit, d’écriture et de restauration visibles"
        ],
        "Adaptateurs locaux CapCut",
        "Adaptateur natif partiel : audit exact, inspecteur des raccords, remarques SQLite liées au couple projet/brouillon et aperçus JPEG avant/après FFmpeg inscrits comme artefacts; templates personnalisés éditables, importables/exportables et précontrôlés avant l’approbation d’application; audit/plan/aperçu CLI fermé; écritures allowlistées avec verrou partagé, sauvegarde, rapport détaillé et vérification des miroirs. Import de l’historique métier web, essai sur copie CapCut et validation GUI/installation restent à faire"
    ),
    module!(
        "reuse",
        "Convertir les légendes CapCut",
        "CapCut",
        "Convertir les légendes Pro en textes standards sur une nouvelle piste idempotente.",
        "/tools?tool=reuse",
        "app/components/capcut-reuse-studio.tsx",
        true,
        [
            "Brouillon CapCut lié/sélectionné",
            "Piste et rapport de conversion"
        ],
        [
            "CapCut fermé",
            "Préflight des marqueurs Pro",
            "Détection d’une piste standard déjà convertie",
            "Un seul brouillon exact"
        ],
        [
            "Actualiser l’inventaire",
            "Examiner le rapport",
            "Prévisualiser et convertir",
            "Vérifier la piste puis copier son identifiant"
        ],
        [
            "Nouvelle piste de textes standards",
            "Rapport avec identifiant et état idempotent"
        ],
        [
            "Erreurs de préflight/conversion visibles",
            "Rapport reconsultable et vérification relançable"
        ],
        "tools/capcut-caption-conversion-service.mjs",
        "adaptateur natif partiel : précontrôle en lecture seule et conversion avec sauvegarde vérifiée, confirmation Desktop, liaison projectId/draftId exacte, rapport affiché dans le module et enregistré avec opération/artefact SQLite; services et installateur r22 testés sur fixtures; essai sur copie réelle et validation visuelle GUI restent à faire"
    ),
    module!(
        "comparison",
        "Assembler Vidéo A + Vidéo B",
        "Montage préparatoire",
        "Comparer deux sources, régler leur présentation et préparer le projet CapCut.",
        "/tools?tool=comparison",
        "app/components/video-comparison-builder.tsx",
        true,
        [
            "Sources A/B et métadonnées : plateforme, URL, identifiants, créateur, titre, chemin, durée, dimensions, empreinte, statut, notes",
            "Sélection native des vidéos, de l’audio et de l’intro motion",
            "Mesure FFprobe : durée, dimensions, cadence, conteneur et codecs",
            "SHA-256 intégral en blocs avec progression et annulation",
            "Rôles haut/bas et quatre modèles de timeline plus modèle personnalisé",
            "Édition manuelle des bornes, layouts, offsets, légendes et notes; ajout/retrait de segments",
            "Prix min/max, devise, région, confiance, hypothèses, inclus/exclus",
            "Hook, révélation, CTA, notes voix/musique",
            "Audio et intro motion optionnels avec durée, placement, volume et fondus",
            "Canevas 9:16, cadence, disposition split, audio source, textes, ouverture CapCut",
            "Recherche du registre média et aperçu des sources"
        ],
        [
            "Deux sources locales absolues, présentes et lisibles",
            "Durées sources positives et identifiants distincts",
            "Fiche liée au projet actif et révision locale courante",
            "Timeline contiguë, curseurs A/B continus et couverture dans les limites des sources",
            "Données prix, format et fichiers optionnels cohérents"
        ],
        [
            "Créer/ouvrir une fiche comparaison dans le projet actif",
            "Rechercher et choisir des vidéos du registre média du projectId courant ou les sélectionner dans Windows; choisir audio et intro motion",
            "Mesurer chaque fichier avec FFprobe et calculer son SHA-256",
            "Suivre la progression ou annuler le calcul d’empreinte",
            "Préécouter l’audio importé et prévisualiser A, B et l’intro avec empreinte vérifiée",
            "Régler les rôles A/B et le modèle",
            "Modifier la timeline segment par segment et ajouter/retirer un plan",
            "Consulter les données comparatives",
            "Prévisualiser la timeline calculée",
            "Copier ou exporter le manifeste et le plan",
            "Exporter le manifeste et le plan",
            "Précontrôler puis ajouter les pistes de comparaison à la fin du brouillon CapCut lié"
        ],
        [
            "Métadonnées techniques et SHA-256 des sources/audio/intro",
            "Lecteur vidéo A/B et intro dans Desktop après import géré et nouvelle vérification SHA-256",
            "Écoute de l’audio importé après conversion PCM et nouvelle vérification SHA-256",
            "Données comparatives et timeline",
            "Manifeste JSON et plan Markdown",
            "Pistes A/B et textes ajoutés sans remplacer les pistes existantes; uniquement des matériaux déjà présents dans CapCut"
        ],
        [
            "Brouillon sauvegardé en nouvelle révision et erreurs visibles",
            "Historique et artefacts par projet",
            "État import source et erreurs CapCut par source affichés"
        ],
        "Service local de comparaison et adaptateur CapCut",
        "Adaptateur natif partiel : fiche/version par projet, quatre modèles, éditeur de timeline manuelle, sélecteurs Windows et recherche vidéo limitée au registre média du projectId courant, mesure FFprobe puis SHA-256 streamé avec progression/annulation, historique SQLite de l’inspection/import, CLI fermée inspect/validate/export, calcul A/B à curseurs indépendants et préflight local; aperçus vidéo A/B/intro depuis Desktop et préécoute audio importée avec SHA-256 revalidé, annulation et abandon des résultats obsolètes; rapports via les actions de consultation/copie/export partagées et historique complet des opérations du projet; append CapCut transactionnel limité aux matériaux déjà présents, avec confirmation Desktop, verrou capcut-write, sauvegarde/restauration et audit; le paquet r20 et l’installateur sont validés sur fixture; essai sur copie réelle et parcours egui visuel restent à valider"
    ),
    module!(
        "motion",
        "Motion",
        "Animation",
        "Composer des séquences et overlays à partir de templates Motion.",
        "/tools?tool=motion",
        "app/components/motion-studio.tsx",
        true,
        [
            "Recherche et template",
            "Champs dynamiques du template",
            "Palette et police",
            "Format du canevas",
            "Mode/couleur de fond",
            "Mode/intensité/durée d’animation",
            "Variante et repère audio",
            "Transparence",
            "Médias image/vidéo/audio et ordre de montage"
        ],
        [
            "Template et champs valides",
            "Médias requis présents",
            "Format, durée et sortie compatibles"
        ],
        [
            "Choisir template et médias",
            "Éditer scènes",
            "Prévisualiser et lire",
            "Exporter la composition"
        ],
        [
            "Aperçu animé",
            "Vidéo/overlay exporté",
            "Manifeste et ressources"
        ],
        [
            "État et erreur d’export affichés",
            "Brouillons de scène maintenus pendant l’édition"
        ],
        "Moteur Motion local et FFmpeg",
        "Portage natif partiel : éditeur des 53 séquences et workspace HyperFrames à 123 templates avec recherche, réglages, slots, légendes, médias projet-isolés, précontrôle, manifestes et rendus allowlistés avec approbation et bail heavy-render; MP4 consultables dans le lecteur partagé des artefacts, SQLite et CLI fermée. Export WebM spécialisé des séquences, contrôle complet des médias, rendu animé des séquences dans le lecteur, raccordement CapCut, validation sur copies et installation autonome restent à valider; overlays gardent leurs commandes allowlistées séparées"
    ),
    module!(
        "dynamic-text",
        "Texte dynamique",
        "Animation",
        "Créer du texte synchronisé, des cues, un SRT et un rendu vidéo.",
        "/tools?tool=dynamic-text",
        "app/components/dynamic-text-workspace.tsx",
        true,
        [
            "Titre du résultat et texte à animer",
            "Template",
            "Durée 3–180 secondes",
            "Couleur accent",
            "Barre de progression activable",
            "Cues synchronisés à 30 fps"
        ],
        [
            "Préflight de cohérence du draft",
            "Durée et cues dans les limites du domaine",
            "Entrées et projet explicites"
        ],
        [
            "Éditer le titre, le texte et la durée",
            "Changer template et couleur",
            "Activer/désactiver la barre de progression",
            "Copier/télécharger SRT et JSON",
            "Rendre l’aperçu MP4 et le rendu final"
        ],
        [
            "Cues",
            "SRT",
            "Manifeste JSON",
            "Aperçu MP4 540p",
            "MP4 final 1080p"
        ],
        [
            "Statut de rendu, progression, annulation et erreurs visibles",
            "Artefact sauvegardé dans le centre de résultats"
        ],
        "Domaine dynamic-text et renderer HyperFrames local",
        "Adaptateur natif partiel : éditeur, précontrôle, cues, exports et rendu HyperFrames 540p/1080p via registre GUI; aperçu MP4 disponible dans le lecteur vidéo partagé des artefacts; la CLI de rendu exige l’approbation Desktop et le rendu installé reste à valider"
    ),
    module!(
        "quiz-video",
        "Quiz vidéo",
        "Animation",
        "Composer les questions et leurs repères puis rendre une vidéo quiz.",
        "/tools?tool=quiz-video",
        "app/components/quiz-video-workspace.tsx",
        true,
        [
            "Titre, question, trois options, réponse correcte et explication",
            "Durée 5–15 secondes",
            "Pays/preset Ghana, Sénégal ou Nigeria",
            "Template et animation",
            "Repères calculés à 30 fps selon la durée"
        ],
        [
            "Structure des questions valide",
            "Repères et durée compatibles",
            "FFmpeg et Chromium headless compatibles",
            "Bail heavy-render, CPU/RAM et espace disque suffisants"
        ],
        [
            "Éditer les champs et choisir la bonne réponse",
            "Choisir pays et template",
            "Copier le prompt, le manifeste ou la demande JSON v1 de rendu",
            "Rendre un aperçu MP4 540p ou le MP4 final 1080p après confirmation GUI"
        ],
        [
            "Vidéo quiz",
            "Manifeste et prompt",
            "Reçu avec empreinte dans Opérations et résultats"
        ],
        [
            "Précontrôle, statut, erreurs de validation/rendu, annulation et artefact vérifié affichés"
        ],
        "Domaine quiz-video et renderer HyperFrames local",
        "Adaptateur natif partiel : édition, précontrôle, manifeste/prompt et rendus HyperFrames 540p/1080p via le registre GUI; aperçu MP4 disponible dans le lecteur vidéo partagé des artefacts; le rendu CLI reste soumis à l’approbation Desktop"
    ),
    module!(
        "frame-animation",
        "Animation des captures CapCut",
        "CapCut",
        "Animer des captures source et préparer leur insertion sur une nouvelle piste.",
        "/tools?tool=frame-animation",
        "app/components/capcut-frame-animation-studio.tsx",
        true,
        [
            "ProjectId/draftId liés et sélection explicite des médias visibles",
            "Mode single, multi combiné ou batch séparé",
            "Densité auto (2 images/s) ou manuelle (30–150 captures)",
            "Durée 1–5 s et audio on/off",
            "Six layouts: flipbook, photo-montage, collage, filmstrip, cards, grid",
            "Ordre chronologique, inverse ou ping-pong",
            "Intensité, mouvement, transition, fond, accent, espacement et nombre d’images héros",
            "Presets et templates personnalisés import/export JSON",
            "Titre de sortie et insertion en fin ou à l’horodatage"
        ],
        [
            "Médias explicites, visibles et décodables",
            "FFmpeg et filtres/encodeurs requis présents",
            "Bail RAM/CPU et verrou partagé",
            "Sauvegardes et médias vérifiés sur leurs volumes",
            "Titres Studio/CapCut strictement identiques",
            "CapCut fermé et position valide avant écriture"
        ],
        [
            "Inspecter le draft et sélectionner les sources",
            "Précontrôler sans lancer de rendu",
            "Capturer et reprendre une session persistée",
            "Configurer, importer ou exporter le template",
            "Rendre le MP4 et consulter les images",
            "Copier/enregistrer les captures et rendus",
            "Ajouter au draft lié sur une nouvelle piste"
        ],
        [
            "Session et captures JPEG",
            "MP4 et rapport avec empreintes SHA-256",
            "Nouvelle piste vérifiée dans le draft CapCut lié"
        ],
        [
            "Sessions, rendus, opérations et artefacts consultables par projet",
            "Progression, annulation et erreurs visibles",
            "Les sources restent intactes et les échecs d’enregistrement ne sont pas silencieux"
        ],
        "Service existant de captures, FFmpeg et adaptateur CapCut",
        "Adaptateur natif partiel : inspection, préflight, captures persistées, aperçu JPEG asynchrone avec SHA-256, copie par blocs sans écrasement, rendu MP4 et ajout transactionnel au draft exact allowlistés; test synthétique capture > rendu > append et runner 6/6; GUI métier complète et empaquetage de ces derniers correctifs restent à valider"
    ),
    module!(
        "visual-variation",
        "Variations visuelles",
        "Rendu",
        "Rendre des variantes surveillées et appliquer les miroirs sûrs dans CapCut.",
        "/tools?tool=visual-variation",
        "app/components/visual-variation-studio.tsx",
        true,
        [
            "Médias sélectionnés ou sélection automatique",
            "Recette visuelle",
            "Surveillance du brouillon",
            "Classification et origines réutilisées/hybrides"
        ],
        [
            "Brouillon lié, empreinte et médias cohérents",
            "Préflight d’espace/ressources",
            "CapCut fermé pour écriture"
        ],
        [
            "Configurer/accuser réception du watcher",
            "Créer et comparer les rendus",
            "Ajouter ou corriger le miroir horizontal sur une nouvelle piste du draft lié"
        ],
        [
            "Variantes vidéo",
            "Rapports et artefacts",
            "Résultat miroir vérifié"
        ],
        [
            "État du watcher et du rendu",
            "Erreurs d’écriture et d’enregistrement visibles"
        ],
        "Service local vidéo/FFmpeg et adaptateur CapCut",
        "Adaptateur natif partiel : inspection, sélection manuelle, précontrôle, quatre recettes de rendu et ajout transactionnel d’une piste miroir au draft exact allowlistés; pistes existantes et miroirs vérifiés, restauration à l’échec/reprise; smoke r20 du paquet vérifié sur fixture CapCut; watcher continu, comparaison/aperçu intégrés, essai sur copie réelle et parcours egui restent à valider"
    ),
    module!(
        "compilation",
        "Compilation rapide",
        "Montage préparatoire",
        "Assembler des plans selon un template et préparer un manifeste CapCut.",
        "/tools?tool=compilation",
        "app/components/capcut-compilation-builder.tsx",
        true,
        [
            "Brouillon sélectionné",
            "Médias ordonnés (tout sélectionner/vider)",
            "Template intégré ou personnalisé enregistrable",
            "Durée 15/30/45/60 secondes",
            "Nom de la nouvelle piste CapCut"
        ],
        [
            "Médias liés et durées lisibles",
            "Template valide",
            "Durée et projet de sortie cohérents"
        ],
        [
            "Sélectionner/ordonner les plans",
            "Choisir/éditer template",
            "Lancer la compilation",
            "Récupérer le résultat"
        ],
        [
            "Manifeste de compilation",
            "Aperçu/rapport",
            "Artefact de résultat"
        ],
        ["Identifiant de job, erreurs et artefact consultables"],
        "Générateur de manifeste CapCut",
        "Adaptateur natif partiel : inspection et précontrôle exacts, modèle éditable, sélection et ordre des médias, durées 15/30/45/60, ajout transactionnel d’une nouvelle piste au draft exact, bail partagé, annulation, audit et reçus SQLite/Desktop via GUI/CLI; résultats limités au projectId actif et actions de consultation/copie/export partagées; scripts empaquetés sous empreinte et 5 tests passent depuis l’installation r20; flux GUI de rendu/append complet et validation visuelle restent à valider"
    ),
    module!(
        "hyperframes",
        "HyperFrames",
        "Animation",
        "Rendre une composition HyperFrames locale et récupérer le MP4 et le rapport.",
        "/tools?tool=hyperframes",
        "app/components/hyperframes-workspace.tsx",
        true,
        [
            "Composition locale du dossier canonique project/<id>/production/hyperframes",
            "Projet natif actif",
            "Qualité preview ou final",
            "Sortie MP4/WebM avec audio déclaré et rapport vérifiés dans Desktop"
        ],
        [
            "projectId existe dans SQLite Desktop",
            "Identité et titre exacts correspondent à project/<id>/Info.md",
            "index.html, hyperframes.json et vendor/gsap.min.js existent dans le dossier production du projet",
            "HyperFrames 0.8.41 et Chrome Headless Shell livrés",
            "FFmpeg et encodeur logiciel H.264 présents",
            "Espace Desktop et bail heavy-render suffisants",
            "Aucun téléchargement de dépendance au lancement"
        ],
        [
            "Choisir l’aperçu ou le rendu standard",
            "Précontrôler sans rendre",
            "Démarrer le rendu après confirmation Desktop",
            "Suivre l’exécution et son annulation",
            "Lire la démo de référence indépendante du projet",
            "Prévisualiser les MP4/WebM du projet actif dans le lecteur partagé Desktop",
            "Consulter et copier les rapports avec contrôle SHA-256",
            "Enregistrer une copie vérifiée des fichiers"
        ],
        [
            "MP4/WebM",
            "Rapport",
            "Artefact sauvegardé",
            "MP4/WebM/VTT de référence"
        ],
        [
            "Historique par projectId avec reçu SHA-256",
            "Erreurs de dépendance, rendu et enregistrement visibles"
        ],
        "HyperFrames 0.8.41, Chrome Headless Shell, FFmpeg et GSAP local",
        "Adaptateur natif partiel : composition locale versionnée; formulaires egui allowlistés de précontrôle et de rendu preview/standard, approbation Desktop et bail RAM/CPU, suivi par phase et annulation; MP4/WebM/rapport Desktop vérifiés par SHA-256 et inscrits dans SQLite. Le module expose le lecteur partagé Desktop, consultation/copie UTF-8 bornée et export vérifié en arrière-plan; historique complet du projet avec durée inconnue explicitée. Rendu réel et annulation active du moteur installé validés dans r33, sans fetch; référence MP4/WebM/VTT embarquée avec exports GUI/CLI immuables et lecteur partagé. Un rendu réel depuis l’interface installée et la validation visuelle du lecteur restent à exécuter"
    ),
    module!(
        "vectorize",
        "Vectoriser une illustration",
        "Illustration",
        "Vectoriser une image, régler son profil et exporter l’animation vers CapCut.",
        "/tools?tool=vectorize",
        "app/components/vectorize-workspace.tsx",
        true,
        [
            "Source importée ou créée depuis CapCut",
            "Profil de vectorisation",
            "Prompt",
            "Projet et piste cible"
        ],
        [
            "Image source lisible",
            "Profil pris en charge",
            "Groupes SVG inspectables",
            "CapCut fermé avant export de piste"
        ],
        [
            "Créer une source depuis CapCut",
            "Prévisualiser",
            "Créer un job",
            "Copier le prompt",
            "Exporter la piste CapCut"
        ],
        [
            "SVG groupé",
            "Aperçu d’animation/MP4",
            "Piste exportée et résultat"
        ],
        [
            "Statut de job/export et erreurs visibles",
            "Artefact sauvegardé"
        ],
        "Python, outils SVG, FFmpeg et adaptateur CapCut",
        "Adaptateur natif partiel : inspection/aperçu des photos CapCut liées, profil et prompt réglables, préflight lié à la révision exacte sans installation automatique, rendu SVG/MP4 approuvé avec progression/empreintes et 9 poses dans SQLite, export append-only approuvé vers une nouvelle piste; rendu réel, retour sur copie et paquet runtime restent à valider"
    ),
    module!(
        "scripts",
        "Scripts agents",
        "Agents",
        "Rechercher les scripts déclarés, lancer/annuler une tâche et consulter son état.",
        "/tools?tool=scripts",
        "app/components/agent-script-manager.tsx",
        false,
        [
            "Projet actif et paramètres de la commande",
            "Filtre de type de script",
            "Mode dry-run"
        ],
        [
            "Commande dans le registre",
            "Entrées conformes au schéma",
            "Runtimes/dépendances préflightés",
            "Bail RAM/CPU et verrous requis"
        ],
        [
            "Rechercher/sélectionner",
            "Prévisualiser/dry-run",
            "Lancer",
            "Annuler",
            "Consulter logs et sorties"
        ],
        ["Opération, logs et artefacts de script"],
        [
            "Historique des exécutions et statuts",
            "Erreurs d’entrée, de dépendance et d’exécution visibles"
        ],
        "Registre agent et scheduler partagé",
        "GUI, pont du registre et CLI en lecture seule raccordés; archive extraite, installateur exécuté depuis le paquet sous un LOCALAPPDATA isolé, runtimes vérifiés et désinstallation avec données conservées; test dans un autre compte Windows et actions métier restent à valider"
    ),
    module!(
        "dossiers",
        "Dossiers et prompts",
        "Projets",
        "Créer un projet par le coordinateur canonique et consulter directement les documents de project/ sans en créer une copie.",
        "/tools?tool=dossiers",
        "app/components/project-dossier-panel.tsx",
        false,
        [
            "Projet Desktop actif, projectId et draftId liés",
            "Titre du projet et titre CapCut exacts",
            "Registre canonique project/ consulté en place",
            "Document Info.md/plan.md/Prompts.md/users.md",
            "Éditeur du contenu users.md",
            "Groupement identifiant/par type",
            "Base locale D1 en lecture seule et empreinte retournée par l’aperçu"
        ],
        [
            "Index source canonique avec compteur immuable",
            "Empreinte D1 identique à l’aperçu avant application CLI",
            "Titre CapCut exactement égal au titre du projet",
            "projectId et draftId non déjà attribués à un autre dossier",
            "Conflits de projet conservés sans remplacer la version active"
        ],
        [
            "Prévisualiser puis créer un projet canonique avec synchronisation Studio/D1, CapCut et Desktop",
            "Prévisualiser puis confirmer la création locale d’un dossier pour un projet Desktop déjà lié",
            "Prévisualiser puis appliquer l’import métier D1 avec son empreinte et --confirm",
            "Parcourir/actualiser les dossiers",
            "Rechercher et trier par type ou identifiant",
            "Lire/copier/exporter Info.md, plan.md, Prompts.md, users.md et les fichiers Prompts/Scenes",
            "Comparer les révisions divergentes",
            "Éditer users.md avec comparaison SHA-256 avant sauvegarde",
            "Générer l’Index Desktop depuis les dossiers locaux"
        ],
        [
            "Info.md, plan.md avec classification à arbitrer, Prompts.md et users.md",
            "Index local avec prochain identifiant",
            "Prompts copiables/téléchargeables",
            "Index source, consignes project/ et mémoire opérationnelle",
            "Reçu D1 avec projets, révisions, liaisons et statut de rejeu idempotent",
            "Opération SQLite avec approbation GUI horodatée",
            "Reçus idempotents et révisions à comparer"
        ],
        [
            "Erreurs de lecture/sauvegarde, conflit d’aperçu et liaison invalide visibles",
            "Index des projets consultable"
        ],
        "Dossier local natif et opérations SQLite",
        "Création disponible dans le formulaire natif et via projects preview-create puis projects create --confirm : le coordinateur partagé vérifie les sources et synchronise automatiquement Desktop. La liste et les documents lisent le registre canonique directement; aucune copie documentaire n’est créée. L’import métier D1 reste une opération distincte, accessible par commandes CLI fermées d’aperçu et d’application par empreinte avec --confirm."
    ),
    module!(
        "media",
        "Classification des médias",
        "Analyse",
        "Classer l’origine, le type et le traitement des médias du projet.",
        "/tools?tool=media",
        "app/components/content-media-classifier.tsx",
        true,
        [
            "Filtres origine/classification/détail d’origine/surface/traitement",
            "Segments d’origine existante ou IA",
            "Étapes de traitement ordonnées"
        ],
        [
            "Projet sélectionné",
            "Média identifié et champs de classification valides",
            "Persistance du projet disponible"
        ],
        [
            "Inspecter puis importer explicitement les médias du draft CapCut lié",
            "Développer un média",
            "Ajouter/retirer des segments d’origine",
            "Ajouter/déplacer/retirer des traitements",
            "Créer un média dérivé",
            "Sauvegarder le projet"
        ],
        [
            "Registre des médias",
            "Résumé de classification",
            "Artefacts média"
        ],
        [
            "Erreurs d’import/sauvegarde visibles",
            "Modifications synchronisées avec le projet"
        ],
        "Registre média local et persistance Studio",
        "Adaptateur natif partiel : catalogue projet, filtres, origine, traitements, dérivés, workflow adaptatif, révisions et opérations SQLite; CLI fermée list/validate/save; inspection CapCut allowlistée dans le module puis import explicite; test sur brouillon de copie et installateur à achever"
    ),
];

#[derive(Clone, Copy, Debug)]
pub struct ReferencePage {
    pub id: &'static str,
    pub title: &'static str,
    pub source_route: &'static str,
    pub source_component: &'static str,
    pub summary: &'static str,
    pub assets: &'static [&'static str],
    pub settings: &'static [&'static str],
    pub actions: &'static [&'static str],
    pub outputs: &'static [&'static str],
    pub source_reference: &'static str,
    pub source_url: &'static str,
    pub native_commands: &'static [&'static str],
    pub native_status: &'static str,
}

pub const REFERENCE_PAGES: &[ReferencePage] = &[
    ReferencePage {
        id: "stickman-mocap",
        title: "Stickman · test mouvement",
        source_route: "/tools/stickman-mocap",
        source_component: "app/tools/stickman-mocap/page.tsx",
        summary: "Ressource de démonstration du mouvement, des poses, du manifeste et du clip de cinq secondes.",
        assets: &[
            "public/demos/stickman-mocap-5s.mp4",
            "public/demos/stickman-mocap-5s.json",
            "public/demos/stickman-mocap-5s-poses/",
        ],
        settings: &["Neuf repères de pose", "Prompt maître de continuité"],
        actions: &[
            "Lire la vidéo",
            "Consulter/télécharger les poses",
            "Copier les prompts",
            "Télécharger le manifeste",
        ],
        outputs: &["MP4 cinq secondes", "JSON de pose", "Neuf PNG"],
        source_reference: "CMU Graphics Lab Motion Capture Database · Subject 90 · Trial 17 « BannanaPeelSlip »",
        source_url: "https://mocap.cs.cmu.edu/search.php?subjectnumber=90",
        native_commands: &[
            "stickman export bundle|manifest|mp4",
            "stickman export pose <1-9>",
        ],
        native_status: "neuf poses, prompts, exports et lecteur vidéo natifs; export MP4 et décodage FFmpeg validés dans le paquet r33 hors dépôt; actions GUI et lecture interactive Release restent à valider",
    },
    ReferencePage {
        id: "stickman-template",
        title: "Stickman · modèle de scène",
        source_route: "/tools/stickman-template",
        source_component: "app/tools/stickman-template/page.tsx",
        summary: "Modèle de scène réutilisable avec personnage, manifeste, aperçu et poses de référence.",
        assets: &[
            "public/demos/stickman-mocap-5s.mp4",
            "public/demos/stickman-mocap-5s.json",
            "public/demos/stickman-mocap-5s-poses/",
        ],
        settings: &[
            "Trois presets graphiques",
            "Prompt personnalisé",
            "Pose et contraintes de continuité",
        ],
        actions: &[
            "Prévisualiser la scène",
            "Copier le prompt",
            "Télécharger le MP4 et le manifeste",
        ],
        outputs: &[
            "Prompt de scène",
            "Manifeste réutilisable",
            "MP4 et poses de référence",
        ],
        source_reference: "",
        source_url: "",
        native_commands: &[
            "stickman export bundle|manifest|mp4",
            "stickman export pose <1-9>",
        ],
        native_status: "trois presets, prompt adapté, exports et lecteur natifs; le MP4 de référence reste commun aux presets comme dans la page web; export/décodage installé r33 vérifiés, actions GUI et lecture interactive Release restent à valider",
    },
];

static MODULE_SEARCH_INDEX: OnceLock<Vec<(&'static ToolModule, String)>> = OnceLock::new();
static REFERENCE_SEARCH_INDEX: OnceLock<Vec<(&'static ReferencePage, String)>> = OnceLock::new();

fn module_search_text(module: &ToolModule) -> String {
    [
        module.id,
        module.title,
        module.category,
        module.summary,
        module.source_route,
        module.source_component,
        module.engine,
        module.native_status,
    ]
    .into_iter()
    .chain(
        [
            module.settings,
            module.preflight,
            module.actions,
            module.outputs,
            module.history_and_errors,
        ]
        .into_iter()
        .flat_map(|items| items.iter().copied()),
    )
    .chain(available_script_ids(module.id).iter().copied())
    .chain(available_native_commands(module.id).iter().copied())
    .collect::<Vec<_>>()
    .join(" ")
    .to_lowercase()
}

fn reference_search_text(page: &ReferencePage) -> String {
    [
        page.id,
        page.title,
        page.source_route,
        page.source_component,
        page.summary,
        page.source_reference,
        page.source_url,
        page.native_status,
    ]
    .into_iter()
    .chain(
        [
            page.assets,
            page.settings,
            page.actions,
            page.outputs,
            page.native_commands,
        ]
        .into_iter()
        .flat_map(|items| items.iter().copied()),
    )
    .collect::<Vec<_>>()
    .join(" ")
    .to_lowercase()
}

fn query_terms(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

fn contains_all_terms(haystack: &str, terms: &[String]) -> bool {
    terms.iter().all(|term| haystack.contains(term))
}

/// Search the parity catalog by module identity, settings, actions, outputs,
/// prerequisites, source, engine, and current native validation status.
/// Metadata is indexed lazily so each UI frame only folds the user's query.
pub fn search_modules(query: &str) -> Vec<&'static ToolModule> {
    let terms = query_terms(query);
    let index = MODULE_SEARCH_INDEX.get_or_init(|| {
        MODULES
            .iter()
            .map(|module| (module, module_search_text(module)))
            .collect()
    });
    index
        .iter()
        .filter(|(_, haystack)| contains_all_terms(haystack, &terms))
        .map(|(module, _)| *module)
        .collect()
}

/// Search the two Stickman reference pages using the same case-insensitive
/// substring behavior as module search.
pub fn search_reference_pages(query: &str) -> Vec<&'static ReferencePage> {
    let terms = query_terms(query);
    let index = REFERENCE_SEARCH_INDEX.get_or_init(|| {
        REFERENCE_PAGES
            .iter()
            .map(|page| (page, reference_search_text(page)))
            .collect()
    });
    index
        .iter()
        .filter(|(_, haystack)| contains_all_terms(haystack, &terms))
        .map(|(page, _)| *page)
        .collect()
}

pub fn find_module(id: &str) -> Option<&'static ToolModule> {
    MODULES.iter().find(|module| module.id == id)
}

/// Existing, allowlisted agent scripts that can be launched from each module.
/// This is deliberately separate from the source-derived actions above: a
/// listed web action is not considered implemented until a matching native
/// command exists and its behavior has been validated.
pub fn available_script_ids(module_id: &str) -> &'static [&'static str] {
    match module_id {
        "captures" => &[
            "video.contact-sheets",
            "video.tools-check",
            "video.preflight",
        ],
        "voice" => &[
            "audio.tts-preflight",
            "audio.tts-generate",
            "audio.capcut-sync-preflight",
            "audio.capcut-sync-apply",
            "audio.voice-audition",
            "audio.voice-polish",
            "audio.voice-transform",
            "audio.kokoro-fr",
        ],
        "capcut" => &[
            "capcut.adapters",
            "capcut.inspect",
            "capcut.split-preflight",
            "capcut.remove-preflight",
            "capcut.transitions-plan",
            "capcut.transitions-apply",
            "capcut.transitions-remove-all",
            "capcut.transitions-restore",
        ],
        "reuse" => &[
            "capcut.caption-conversion-preflight",
            "capcut.caption-conversion-apply",
        ],
        "motion" => &[
            "opentoonz.preflight",
            "opentoonz.render",
            "video.motion-template-preflight",
            "video.motion-template-render",
            "video.overlay-render",
            "video.overlay-preview",
        ],
        "dynamic-text" => &["video.dynamic-text-preflight", "video.dynamic-text-render"],
        "quiz-video" => &["quiz-video.preflight", "quiz-video.render"],
        "hyperframes" => &["hyperframes.preflight", "hyperframes.render"],
        "frame-animation" => &[
            "capcut.frame-animation-inspect",
            "capcut.frame-animation-preflight",
            "capcut.frame-animation-capture",
            "capcut.frame-animation-render",
            "capcut.frame-animation-insert",
        ],
        "comparison" => &[
            "capcut.comparison-append-preflight",
            "capcut.comparison-append",
        ],
        "visual-variation" => &[
            "capcut.visual-variation-inspect",
            "capcut.visual-variation-preflight",
            "capcut.visual-variation-mirror",
            "capcut.visual-variation-render",
            "capcut.visual-variation-watch-status",
            "capcut.visual-variation-watch-start",
            "capcut.visual-variation-watch-stop",
        ],
        "media" => &["capcut.visual-variation-inspect"],
        "audio" => &[
            "audacity.health",
            "audacity.projects",
            "audacity.project-info",
            "audacity.link-preflight",
            "audacity.link-status",
            "audacity.link-save",
            "audacity.watch-status",
            "audacity.watch-start",
            "audacity.watch-stop",
            "audacity.run-files",
            "audacity.run-approve",
            "audacity.capcut-preflight",
            "audacity.capcut-apply",
        ],
        "compilation" => &[
            "capcut.compilation-inspect",
            "capcut.compilation-preflight",
            "capcut.compilation-run",
        ],
        "speech" => &[
            "speech.sources",
            "speech.preview-frame",
            "speech.preflight",
            "speech.analyze",
            "speech.separate-copy",
        ],
        "vectorize" => &["vectorize.preflight", "vectorize.run", "vectorize.export"],
        // The canonical project registry audit is read-only and required before
        // project operations. Mutations stay on the explicit shared coordinator.
        "dossiers" => &["project.registry-audit"],
        _ => &[],
    }
}

pub const ARTIFACT_COMMANDS: &[&str] = &[
    "artifacts <project-id>",
    "artifacts page <project-id> <offset> <limit>",
    "artifacts text <project-id> <artifact-id> [<offset-bytes> <limit-bytes>]",
    "artifacts export <project-id> <artifact-id> <absolute-destination>",
];

pub const OPERATION_COMMANDS: &[&str] = &[
    "operations <project-id>",
    "operations page <project-id> <offset> <limit>",
    "operations show <project-id> <operation-id>",
];

pub const AGENT_COMMANDS: &[&str] = &[
    "agent context [project-id]",
    "agent capabilities [module-id]",
    "browser cdp",
    "projects list [<offset> <limit>]",
    "projects show <project-id>",
    "--compact <command>",
    "next-task <run-id> [--claim <agent-id>]",
    "task-claim release <run-id> <task-id> <agent-id>",
    "submit-task <run-id> <task-id> <result.json>",
    "show <run-id> [--summary]",
    "help",
];

pub const SCRIPT_COMMANDS: &[&str] = &[
    "scripts list",
    "scripts history <project-id>",
    "scripts plan <request.json>",
    "scripts run <request.json>",
    "scripts show <project-id> <run-id>",
    "scripts cancel <project-id> <run-id>",
];

pub fn available_native_commands(module_id: &str) -> &'static [&'static str] {
    match module_id {
        "hyperframes" => &[
            "hyperframes resources",
            "hyperframes export-reference <mp4|webm|captions> <absolute-directory>",
        ],
        "dossiers" => &[
            "projects preview-create <title>",
            "projects create <title> --confirm",
            "projects sync",
            "import-d1-preview <readonly-sqlite-file>",
            "import-d1-apply <readonly-sqlite-file> <source-fingerprint> --confirm",
            "dossiers list",
            "dossiers show <folder-id>",
            "dossiers preview-create <project-id>",
        ],
        "comparison" => &[
            "comparison inspect <request.json>",
            "comparison validate <request.json>",
            "comparison export <request.json>",
        ],
        "speech" => &[
            "speech validate <request.json>",
            "speech export <request.json>",
            "speech separation-plan <request.json>",
        ],
        "dynamic-text" => &[
            "dynamic-text validate <request.json>",
            "dynamic-text export <request.json>",
        ],
        "quiz-video" => &[
            "quiz-video validate <request.json>",
            "quiz-video export <request.json>",
        ],
        "media" => &[
            "media list <project-id>",
            "media search <project-id> <query>",
            "media validate <request.json>",
            "media save <request.json>",
        ],
        "vectorize" => &["vectorize sources <project-id>"],
        "captures" => &[
            "captures sources <project-id>",
            "captures resolve-source <project-id> <media-id>",
            "captures preflight <request.json>",
        ],
        "capcut" => &[
            "capcut audit <project-id>",
            "capcut cut-preview <request.json>",
            "capcut transitions-plan <request.json>",
        ],
        "motion" => &[
            "motion catalog",
            "motion show <project-id>",
            "motion validate <request.json>",
            "motion export <request.json>",
            "motion templates catalog",
            "motion templates show <project-id>",
            "motion templates validate <request.json>",
            "motion templates export <request.json>",
            "motion templates recipe <request.json>",
        ],
        _ => &[],
    }
}

pub fn execution_status(id: &str) -> &'static str {
    match id {
        "scripts" => "native_gui_cli_partial_isolated_install_validated",
        "captures" | "dossiers" | "frame-animation" | "compilation" | "hyperframes" => {
            "native_adapter_partial"
        }
        "reuse" | "capcut" | "motion" => "native_adapter_partial",
        "dynamic-text" | "quiz-video" | "visual-variation" | "media" | "comparison"
        | "vectorize" | "speech" | "audio" | "voice" => "native_adapter_partial",
        _ => "catalogued_native_adapter_pending",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn shared_search_covers_modules_settings_actions_and_engines() {
        assert_eq!(search_modules("  ").len(), MODULES.len());
        assert!(
            search_modules("FUSIONNER les silences courts")
                .iter()
                .any(|module| module.id == "speech")
        );
        assert!(
            search_modules("whisper.cpp")
                .iter()
                .any(|module| module.id == "speech")
        );
        assert!(
            search_modules("motion templates export")
                .iter()
                .any(|module| module.id == "motion")
        );
        assert!(
            search_modules("planche brief timeline")
                .iter()
                .any(|module| module.id == "captures")
        );
        assert!(search_modules("aucun résultat attendu").is_empty());
    }

    #[test]
    fn shared_search_includes_both_stickman_reference_pages() {
        assert_eq!(search_reference_pages("").len(), REFERENCE_PAGES.len());
        assert!(
            search_reference_pages("TÉLÉCHARGER les poses")
                .iter()
                .any(|page| page.id == "stickman-mocap")
        );
        assert!(search_reference_pages("not-a-resource").is_empty());
    }

    #[test]
    fn catalog_covers_all_eighteen_tools_and_two_reference_pages() {
        assert_eq!(MODULES.len(), 18);
        assert_eq!(REFERENCE_PAGES.len(), 2);
        let ids: HashSet<_> = MODULES.iter().map(|module| module.id).collect();
        assert_eq!(
            ids.len(),
            18,
            "les identifiants de modules doivent être uniques"
        );
        for module in MODULES {
            assert!(!module.title.is_empty());
            assert!(!module.source_component.is_empty());
            assert!(!module.settings.is_empty());
            assert!(!module.preflight.is_empty());
            assert!(!module.actions.is_empty());
            assert!(!module.outputs.is_empty());
            assert!(!module.history_and_errors.is_empty());
            assert!(!module.source_route.is_empty());
            assert!(!module.engine.is_empty());
            if module.id == "scripts" {
                assert!(module.native_status.contains("pont du registre"));
            } else if module.id == "dossiers" {
                assert!(module.native_status.contains("coordinateur partagé"));
                assert!(module.native_status.contains("opération distincte"));
            } else if module.id == "captures" {
                assert!(module.native_status.contains("Portage natif partiel"));
            } else if module.id == "dynamic-text" {
                assert!(
                    module
                        .native_status
                        .to_lowercase()
                        .contains("adaptateur natif partiel")
                );
            } else if module.id == "voice" {
                assert!(
                    module
                        .native_status
                        .to_lowercase()
                        .contains("adaptateur natif partiel")
                );
            } else if module.id == "motion" {
                assert!(module.native_status.contains("Portage natif partiel"));
            } else {
                assert!(
                    module.native_status.to_lowercase().contains("adaptateur"),
                    "{} : statut natif incohérent : {}",
                    module.id,
                    module.native_status
                );
            }
        }
        assert_eq!(
            available_script_ids("quiz-video"),
            &["quiz-video.preflight", "quiz-video.render"]
        );
        assert_eq!(
            available_script_ids("hyperframes"),
            &["hyperframes.preflight", "hyperframes.render"]
        );
        let hyperframes = find_module("hyperframes").unwrap();
        assert_eq!(execution_status("hyperframes"), "native_adapter_partial");
        assert!(hyperframes.native_status.contains("formulaires egui"));
        assert!(
            hyperframes
                .native_status
                .contains("Un rendu réel depuis l’interface installée")
        );
        assert!(!available_script_ids("dossiers").contains(&"quiz-video.render"));
        for page in REFERENCE_PAGES {
            assert!(!page.source_component.is_empty());
            assert!(!page.actions.is_empty());
            assert!(!page.outputs.is_empty());
            assert!(
                page.native_commands
                    .contains(&"stickman export bundle|manifest|mp4")
            );
            assert!(page.native_commands.contains(&"stickman export pose <1-9>"));
            assert!(!page.native_status.is_empty());
        }
    }

    #[test]
    fn stickman_catalog_copies_agent_commands_and_the_mocap_source_without_opening_a_browser() {
        let mocap = REFERENCE_PAGES
            .iter()
            .find(|page| page.id == "stickman-mocap")
            .unwrap();
        assert!(
            mocap
                .source_reference
                .contains("CMU Graphics Lab Motion Capture Database")
        );
        assert_eq!(
            mocap.source_url,
            "https://mocap.cs.cmu.edu/search.php?subjectnumber=90"
        );
        assert!(
            REFERENCE_PAGES
                .iter()
                .find(|page| page.id == "stickman-template")
                .unwrap()
                .source_url
                .is_empty()
        );
    }

    #[test]
    fn module_action_shortcuts_only_reference_registered_script_ids() {
        let registered: HashSet<&str> = [
            "video.contact-sheets",
            "video.tools-check",
            "video.preflight",
            "audio.tts-preflight",
            "audio.tts-generate",
            "capcut.frame-animation-inspect",
            "capcut.frame-animation-preflight",
            "capcut.frame-animation-capture",
            "capcut.frame-animation-render",
            "capcut.frame-animation-insert",
            "capcut.comparison-append-preflight",
            "capcut.comparison-append",
            "audio.voice-audition",
            "audio.voice-polish",
            "audio.voice-transform",
            "audio.kokoro-fr",
            "audio.tts-preflight",
            "audio.tts-generate",
            "audio.capcut-sync-preflight",
            "audio.capcut-sync-apply",
            "capcut.adapters",
            "capcut.inspect",
            "capcut.split-preflight",
            "capcut.split-apply",
            "capcut.remove-preflight",
            "capcut.remove-apply",
            "capcut.production-export",
            "capcut.overlay-insert",
            "capcut.transitions-plan",
            "capcut.transitions-apply",
            "capcut.transitions-remove-all",
            "capcut.transitions-restore",
            "capcut.caption-conversion-preflight",
            "capcut.caption-conversion-apply",
            "capcut.compilation-inspect",
            "capcut.compilation-preflight",
            "capcut.compilation-run",
            "audacity.health",
            "audacity.projects",
            "audacity.project-info",
            "audacity.link-preflight",
            "audacity.link-status",
            "audacity.link-save",
            "audacity.watch-status",
            "audacity.watch-start",
            "audacity.watch-stop",
            "audacity.run-files",
            "audacity.run-approve",
            "audacity.capcut-preflight",
            "audacity.capcut-apply",
            "speech.sources",
            "speech.preview-frame",
            "speech.preflight",
            "speech.analyze",
            "speech.separate-copy",
            "video.overlay-render",
            "video.overlay-preview",
            "video.capcut-manifest",
            "video.motion-template-preflight",
            "video.motion-template-render",
            "video.dynamic-text-preflight",
            "video.dynamic-text-render",
            "project.registry-audit",
            "project.dossier-audit",
            "project.dossier-index",
            "project.type-reconcile",
            "project.dossier-create",
            "project.full-preflight",
            "quiz-video.preflight",
            "quiz-video.render",
            "capcut.visual-variation-inspect",
            "capcut.visual-variation-preflight",
            "capcut.visual-variation-mirror",
            "capcut.visual-variation-render",
            "capcut.visual-variation-watch-status",
            "capcut.visual-variation-watch-start",
            "capcut.visual-variation-watch-stop",
            "hyperframes.preflight",
            "hyperframes.render",
            "vectorize.preflight",
            "vectorize.run",
            "vectorize.export",
            "opentoonz.preflight",
            "opentoonz.render",
        ]
        .into_iter()
        .collect();
        for module in MODULES {
            for script_id in available_script_ids(module.id) {
                assert!(
                    registered.contains(script_id),
                    "{} references unknown script {script_id}",
                    module.id
                );
            }
        }
    }

    #[test]
    fn native_commands_are_closed_and_scoped_to_catalogued_modules() {
        assert_eq!(available_native_commands("dynamic-text").len(), 2);
        assert!(
            available_native_commands("dynamic-text")
                .iter()
                .all(|command| command.starts_with("dynamic-text "))
        );
        assert_eq!(available_native_commands("quiz-video").len(), 2);
        assert!(
            available_native_commands("quiz-video")
                .iter()
                .all(|command| command.starts_with("quiz-video "))
        );
        assert_eq!(available_native_commands("media").len(), 4);
        assert!(available_native_commands("media").contains(&"media search <project-id> <query>"));
        assert!(
            available_native_commands("media")
                .iter()
                .all(|command| command.starts_with("media "))
        );
        assert_eq!(available_native_commands("comparison").len(), 3);
        assert!(
            available_native_commands("comparison")
                .iter()
                .all(|command| command.starts_with("comparison "))
        );
        assert_eq!(
            available_native_commands("vectorize"),
            &["vectorize sources <project-id>"]
        );
        assert_eq!(
            available_native_commands("capcut"),
            &[
                "capcut audit <project-id>",
                "capcut cut-preview <request.json>",
                "capcut transitions-plan <request.json>"
            ]
        );
        assert_eq!(
            available_native_commands("captures"),
            &[
                "captures sources <project-id>",
                "captures resolve-source <project-id> <media-id>",
                "captures preflight <request.json>"
            ]
        );
        assert_eq!(available_native_commands("speech").len(), 3);
        assert!(
            available_native_commands("speech").contains(&"speech separation-plan <request.json>")
        );
        assert!(
            available_native_commands("speech")
                .iter()
                .all(|command| command.starts_with("speech "))
        );
        assert_eq!(available_native_commands("motion").len(), 9);
        assert!(available_native_commands("motion").contains(&"motion templates catalog"));
        assert!(
            available_native_commands("motion").contains(&"motion templates export <request.json>")
        );
        assert!(
            available_native_commands("motion").contains(&"motion templates recipe <request.json>")
        );
        assert_eq!(
            available_script_ids("speech"),
            &[
                "speech.sources",
                "speech.preview-frame",
                "speech.preflight",
                "speech.analyze",
                "speech.separate-copy"
            ]
        );
        assert!(available_script_ids("voice").contains(&"audio.capcut-sync-preflight"));
        assert!(available_script_ids("voice").contains(&"audio.capcut-sync-apply"));
        assert!(available_script_ids("voice").contains(&"audio.voice-transform"));
    }

    #[test]
    fn partial_module_status_matches_connected_desktop_adapters() {
        assert_eq!(
            execution_status("scripts"),
            "native_gui_cli_partial_isolated_install_validated"
        );
        assert_eq!(execution_status("capcut"), "native_adapter_partial");
        assert_eq!(execution_status("motion"), "native_adapter_partial");
        assert_eq!(available_script_ids("capcut").len(), 8);
        assert_eq!(
            available_script_ids("motion"),
            &[
                "opentoonz.preflight",
                "opentoonz.render",
                "video.motion-template-preflight",
                "video.motion-template-render",
                "video.overlay-render",
                "video.overlay-preview"
            ]
        );
        assert_eq!(available_script_ids("comparison").len(), 2);
        assert!(
            find_module("capcut")
                .unwrap()
                .native_status
                .contains("inspecteur des raccords")
        );
        let motion_status = find_module("motion").unwrap().native_status;
        assert!(motion_status.contains("workspace HyperFrames à 123 templates"));
        assert!(motion_status.contains("MP4 consultables dans le lecteur partagé des artefacts"));
        let compilation_status = find_module("compilation").unwrap().native_status;
        assert!(compilation_status.contains("résultats limités au projectId actif"));
        assert!(compilation_status.contains("actions de consultation/copie/export partagées"));
        assert_eq!(execution_status("speech"), "native_adapter_partial");
        assert_eq!(execution_status("audio"), "native_adapter_partial");
        assert_eq!(execution_status("voice"), "native_adapter_partial");
        let dynamic_text_status = find_module("dynamic-text").unwrap().native_status;
        assert!(dynamic_text_status.contains("lecteur vidéo partagé"));
        assert!(dynamic_text_status.contains("rendu installé reste à valider"));
        assert!(!dynamic_text_status.contains("pas de lecteur vidéo intégré"));
        let quiz_video_status = find_module("quiz-video").unwrap().native_status;
        assert!(quiz_video_status.contains("lecteur vidéo partagé"));
        assert!(!quiz_video_status.contains("pas de lecteur MP4 intégré"));
        assert_eq!(
            available_script_ids("audio"),
            &[
                "audacity.health",
                "audacity.projects",
                "audacity.project-info",
                "audacity.link-preflight",
                "audacity.link-status",
                "audacity.link-save",
                "audacity.watch-status",
                "audacity.watch-start",
                "audacity.watch-stop",
                "audacity.run-files",
                "audacity.run-approve",
                "audacity.capcut-preflight",
                "audacity.capcut-apply",
            ]
        );
        assert_eq!(execution_status("vectorize"), "native_adapter_partial");
    }

    #[test]
    fn unbound_or_destructive_capcut_writers_are_not_advertised_to_native_agents() {
        for script_id in [
            "capcut.split-apply",
            "capcut.remove-apply",
            "capcut.production-export",
            "capcut.overlay-insert",
        ] {
            assert!(!available_script_ids("capcut").contains(&script_id));
            assert!(!available_script_ids("motion").contains(&script_id));
        }
    }
}
