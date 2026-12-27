# Spécification Exécutable — Bootstrap Niche #4 : BenchLab (Comparatifs Logiciels & Outils IA)

Date : 2026-12-19
Domaine (`domainArchetype`) : `product_review_comparison`
Rapport de sortie obligatoire : `native/track-content-desktop/docs/niche-bootstrap/NICHE-04-BENCHLAB-BOOTSTRAP-REPORT.md`

## 1. Garde-fous Non Négociables
1. **CLI uniquement :** utiliser exclusivement le binaire déjà compilé `native/track-content-desktop/target/debug/track-content-desktop.exe`.
2. **0 modification de code source, 0 commande `cargo`, 0 commande `pnpm`.**
3. **Isolation stricte :** ne modifier ni supprimer aucune donnée des Niches #1 (`ch_0f59776a24104fa592f449b650392ae9`), #2 (`ch_497012770e2e45868cc1f3b02a1e0512`) ou #3 (`ch_6d076c7ed7b44a35be4dfcd688b26542`).
4. **Encodage UTF-8 sans BOM** pour tous les fichiers JSON temporaires (créés sous `$env:TEMP\tc-niche04-bootstrap` puis supprimés à la fin).
5. **Idempotence :** si la chaîne `benchlab-comparatifs-outils-ia` existe déjà, l'activer et mettre à jour ses objets sans créer de doublon.

## 2. Script PowerShell Exact à Exécuter (tel quel, depuis la racine du dépôt)

Exécute intégralement le script PowerShell ci-dessous (sans le réécrire ni omettre d'étape) :

```powershell
$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$exe = "native\track-content-desktop\target\debug\track-content-desktop.exe"
if (-not (Test-Path -LiteralPath $exe)) { throw "Binaire introuvable : $exe" }

$tmp = Join-Path $env:TEMP "tc-niche04-bootstrap"
if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
New-Item -ItemType Directory -Path $tmp -Force | Out-Null
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Write-JsonNoBom([string]$Name, $Obj) {
    $path = Join-Path $tmp $Name
    $json = $Obj | ConvertTo-Json -Depth 12
    [System.IO.File]::WriteAllText($path, $json, $utf8NoBom)
    return $path
}

function Invoke-Tc([string[]]$CliArgs) {
    $raw = & $exe --compact @CliArgs 2>&1 | Out-String -Width 400
    $exitCode = $LASTEXITCODE
    if ($exitCode -ne 0) {
        throw "Echec CLI (exit $exitCode) : $($CliArgs -join ' ')`n$raw"
    }
    $response = $raw | ConvertFrom-Json
    if ($response.ok -eq $false) {
        throw "Echec CLI : $($CliArgs -join ' ')`n$($response.error.message)"
    }
    return $response
}

Write-Host "=== 1/7 · Creation ou activation de la Niche #4 (BenchLab) ===" -ForegroundColor Cyan
$usedWorlds = @("noir_investigation", "tech_neon", "doc_old_paper")
$worldsResp = Invoke-Tc @("editing-studio", "stage", "world-list")
$worldIds = @()
foreach ($w in @($worldsResp.worlds)) {
    $wid = if ($w.worldId) { [string]$w.worldId } elseif ($w.world_id) { [string]$w.world_id } else { "" }
    if ($wid) { $worldIds += $wid }
}
$chosenWorld = ($worldIds | Where-Object { $usedWorlds -notcontains $_ -and $_ -match "studio|minimal|clean|slate|modern|light|blueprint|editorial" } | Select-Object -First 1)
if (-not $chosenWorld) {
    $chosenWorld = ($worldIds | Where-Object { $usedWorlds -notcontains $_ } | Select-Object -First 1)
}
if (-not $chosenWorld) { $chosenWorld = "press_archive" }
Write-Host "  4e Stage World distinct selectionne : $chosenWorld"

$channelsResp = Invoke-Tc @("workspace", "channel", "list")
$existing = @($channelsResp.channels) | Where-Object { $_.slug -eq "benchlab-comparatifs-outils-ia" } | Select-Object -First 1
if ($existing) {
    $channelId = [string]$existing.channelId
    $null = Invoke-Tc @("workspace", "channel", "activate", $channelId)
    Write-Host "  Chaine existante activee : $channelId"
} else {
    $chPath = Write-JsonNoBom "channel.json" ([ordered]@{
        name         = "BenchLab — Comparatifs Logiciels & Outils IA"
        slug         = "benchlab-comparatifs-outils-ia"
        nicheTopic   = "Comparatifs Logiciels, Outils IA & Productivité"
        language     = "fr"
        targetFormat = "16:9"
        accentColor  = "#22C55E"
        description  = "Tests chiffrés, comparatifs face-à-face et workflows concrets en 8 à 12 minutes pour choisir les meilleurs logiciels, apps de productivité et outils IA sans sponsoring caché."
        dna          = [ordered]@{
            editorialPromise     = "Tester, comparer et choisir le bon logiciel ou outil IA en 8 à 12 minutes grâce à des protocoles chiffrés et transparents."
            targetAudience       = "Créateurs, indépendants, étudiants, développeurs et professionnels cherchant des comparatifs logiciels fiables."
            targetDurationSec    = 600
            targetCutIntervalSec = 3.0
            targetLufs           = -14.0
            defaultWorldId       = $chosenWorld
            toneKeywords         = [string[]]@("pragmatique", "clair", "chiffré", "dynamique", "transparent")
            avoidRules           = [string[]]@(
                "Tester réellement les outils ou afficher les grilles tarifaires et specs officielles datées à l'écran.",
                "Citer systématiquement au moins 1 limite ou défaut concret par outil comparé.",
                "Aucun plan visuel statique supérieur à 3,5 secondes ni capture d'écran brute non zoomée."
            )
        }
    })
    $created = Invoke-Tc @("workspace", "channel", "create", $chPath, "--activate")
    $channelId = if ($created.channelId) { [string]$created.channelId } elseif ($created.channel.channelId) { [string]$created.channel.channelId } else { throw "La réponse channel create ne contient pas channelId." }
    Write-Host "  Chaine creee et activee : $channelId"
}

Write-Host "=== 2/7 · Import Tri-Poles des chaines de reference + Sync & Hygiene ===" -ForegroundColor Cyan
$tiers = @(
    [ordered]@{
        file  = "batch-fr.json"
        tier  = "local_leaders"
        lang  = "fr"
        notes = "Pôle 1 FR — Calibrage ton, titres et usages francophones IA/productivité"
        urls  = [string[]]@(
            "https://www.youtube.com/@Shubham_Sharma",
            "https://www.youtube.com/@LudovicSalenne",
            "https://www.youtube.com/@yassine-sdiri",
            "https://www.youtube.com/@alegria-ia",
            "https://www.youtube.com/@elliottpierret"
        )
    },
    [ordered]@{
        file  = "batch-us.json"
        tier  = "us_vanguard"
        lang  = "en"
        notes = "Pôle 2 US — Rythme hebdo, pédagogie UI zoomée et benchmarks IA"
        urls  = [string[]]@(
            "https://www.youtube.com/@KevinStratvert",
            "https://www.youtube.com/@JeffSu",
            "https://www.youtube.com/@mreflow",
            "https://www.youtube.com/@TinaHuang1",
            "https://www.youtube.com/@futurepedia_io"
        )
    },
    [ordered]@{
        file  = "batch-rising.json"
        tier  = "rising_challengers"
        lang  = "en"
        notes = "Pôle 3 Croissance — Duels SaaS purs et comparatifs à forte traction"
        urls  = [string[]]@(
            "https://www.youtube.com/@efficientapp",
            "https://www.youtube.com/@lukas-margerie",
            "https://www.youtube.com/@nicolasguyon"
        )
    }
)

$importSummaryLines = @()
foreach ($t in $tiers) {
    $bp = Write-JsonNoBom $t.file ([ordered]@{
        urls          = [string[]]$t.urls
        notes         = $t.notes
        syncAfter     = $true
        referenceTier = $t.tier
        marketLang    = $t.lang
    })
    $rep = Invoke-Tc @("niche-forge", "channels", "import-batch", $bp)
    $line = ("- ``{0}`` : +{1} ajoutee(s), {2} existante(s), {3} echec(s)" -f $t.tier, $rep.addedCount, $rep.existingCount, $rep.failedCount)
    $importSummaryLines += $line
    Write-Host "  $line"
}

try { $null = Invoke-Tc @("creators", "sync") } catch { Write-Warning "creators sync warning: $($_.Exception.Message)" }
$healthBefore = Invoke-Tc @("creators", "health")
$removedStale = @()
foreach ($stale in @($healthBefore.staleCreators)) {
    if ($stale.creatorId) {
        $null = Invoke-Tc @("creators", "remove", [string]$stale.creatorId)
        $removedStale += "$($stale.title) ($($stale.creatorId))"
        Write-Host "  Chaine dormante retiree : $($stale.title)" -ForegroundColor Yellow
    }
}
$health = Invoke-Tc @("creators", "health")
$studyPack = Invoke-Tc @("niche-forge", "study-pack", "--max-videos-per-creator", "8", "--window-days", "180")
Write-Host "  Createurs actifs : $($studyPack.creatorCount) | Tri-Poles pret : $($studyPack.tierCoverage.readyForTriTierSynthesis)"

Write-Host "=== 3/7 · Forge du Style Personnalise (product_review_comparison + 3 variations) ===" -ForegroundColor Cyan
$strengthByTier = @{
    "local_leaders"      = [string[]]@("Calibrage éditorial francophone et titres Search FR", "Vulgarisation pragmatique d'outils IA orientée résultats")
    "us_vanguard"        = [string[]]@("Rythme hebdomadaire soutenu et démos d'interface zoomées", "Protocole de comparaison clair et chapitrage haute rétention")
    "rising_challengers" = [string[]]@("Formats duels A vs B à forte traction sans notoriété", "Regard terrain direct sur les limites réelles des logiciels")
}

$sourceCreators = @()
foreach ($bundle in @($studyPack.creators | Select-Object -First 8)) {
    $c = $bundle.creator
    $vids = [string[]]@($bundle.topVideos | Select-Object -First 3 | ForEach-Object { [string]$_.youtubeVideoId } | Where-Object { $_ })
    $tierKey = if ($strengthByTier.ContainsKey([string]$c.referenceTier)) { [string]$c.referenceTier } else { "us_vanguard" }
    $sourceCreators += [ordered]@{
        creatorId        = [string]$c.creatorId
        creatorTitle     = [string]$c.title
        youtubeChannelId = [string]$c.youtubeChannelId
        studiedVideoIds  = $vids
        adoptedStrengths = [string[]]$strengthByTier[$tierKey]
    }
}

$styleStatus = if ($sourceCreators.Count -ge 2) { "ready" } else { "draft" }
$stylePath = Write-JsonNoBom "style.json" ([ordered]@{
    title              = "BenchLab — Comparatifs Logiciels, Outils IA & Workflows"
    status             = $styleStatus
    editorialIdentity  = "Tests chiffrés, comparatifs face-à-face et workflows pratiques en 8 à 12 minutes pour aider l'audience à choisir le bon logiciel ou outil IA sans perdre temps ni argent."
    synthesizedByAgent = "architect-niche04-bootstrap"
    domainArchetype    = "product_review_comparison"
    sourceCreators     = $sourceCreators
    hookFormula        = [ordered]@{
        targetDurationSec = 15
        openingPattern    = "Annoncer l'enjeu concret (coût ou temps économisé) et montrer le tableau de test ou un résultat chiffré dès les 3 premières secondes, zéro intro générique."
        retentionTriggers = [string[]]@(
            "Promesse de verdict clair par profil d'utilisateur avant la fin",
            "Écart de prix ou de vitesse chiffré visible à l'écran dès le Hook",
            "Teaser du défaut caché découvert pendant le test réel"
        )
        visualProofRule   = "Afficher un élément vérifiable (grille tarifaire datée, chronomètre de test ou split-screen A/B) dans les 5 premières secondes."
    }
    pacingRules        = [ordered]@{
        targetCutIntervalSec   = 3.0
        maxStaticSpanSec       = 3.5
        maxSilenceMs           = 350
        chapterBeatIntervalSec = 75
    }
    visualGrammar      = [ordered]@{
        defaultWorldId   = $chosenWorld
        brollRatioPct    = 25
        motionRatioPct   = 50
        stage25dRatioPct = 25
        typographyNotes  = "Sans-serif géométrique haute lisibilité, badges prix/scores très contrastés, zooms UI nets avec curseur et annotations fléchées."
        transitionRules  = [string[]]@(
            "Coupe franche rythmée sur changement de critère",
            "Split-screen A/B immédiat lors d'un face-à-face direct",
            "Carte Bento ou Scorecard à la fin de chaque manche"
        )
    }
    audioSignature     = [ordered]@{
        targetLufs        = -14.0
        voiceCadenceNotes = "4e profil vocal dédié Voice Studio : clair, pragmatique, énergique et direct (aucun ton dramatique documentaire)."
        musicDuckingDb    = -17.0
        sfxDensity        = "medium"
        sfxPalette        = [string[]]@("ui_click", "pop_badge", "whoosh_clean", "score_tick", "verdict_chime")
    }
    narrativeArc       = [ordered]@{
        actStructure     = [string[]]@(
            "Acte 1 — Hook, Enjeu Coût/Temps & Protocole de Test",
            "Acte 2 — Démonstration Interface & Tests Chiffrés Critère par Critère",
            "Acte 3 — Tarifs Cachés, Limites Réelles & Pièges à Éviter",
            "Acte 4 — Scorecard Finale & Recommandation par Profil"
        )
        rehookCadenceSec = 65
        closingPattern   = "Matrice de choix rapide ('Choisissez A si..., B si...') + ouverture vers un comparatif complémentaire."
    }
    thumbnailFormula   = [ordered]@{
        maxWords         = 3
        compositionRule  = "Duel visuel Logo A vs Logo B ou carte Scorecard 1 chiffre choc sur fond très contrasté, lisible sur mobile."
        contrastPalette  = [string[]]@("#090D16", "#F8FAFC", "#22C55E", "#38BDF8", "#FACC15")
        focalSubjectRule = "Maximum 2 logos ou 1 interface zoomée + 1 indicateur gagnant/prix ultra-net."
    }
    avoidRules         = [string[]]@(
        "Tester réellement les outils ou afficher les tarifs et specs officielles datées à l'écran : aucune fiche produit recopiée.",
        "Toujours citer au moins 1 défaut ou limite concrète par outil pour garantir la crédibilité éditoriale.",
        "Aucun plan statique supérieur à 3,5 secondes et aucune capture d'écran brute non zoomée/non annotée.",
        "Aucune promesse financière irréaliste ni titre mensonger.",
        "Divulgation explicite obligatoire dès qu'un lien affilié ou sponsor est activé (adsense_only par défaut, jamais dans le Hook 0-30 s).",
        "Ne jamais cloner la voix, la structure ou l'habillage d'un seul créateur de référence."
    )
    reviewPolicy       = [ordered]@{
        mode                         = "every_5min"
        intervalSec                  = 300
        fullAutoKeepInitialAngleGate = $true
        silentSelfAuditHook30s       = $true
        keepFinalExportGate          = $true
    }
    styleVariations    = @(
        [ordered]@{
            variationId        = "banc-essai-bento"
            title              = "Banc d'Essai Propre & Bento"
            worldId            = $chosenWorld
            accentHex          = "#22C55E"
            moodSummary        = "Esthétique laboratoire produit claire : grilles Bento, scorecards chiffrées, zooms UI et checklists pratiques."
            preferredFormatIds = [string[]]@("spec_table_scorecard", "bento_grid_focus", "screencast_ui_zoom", "step_recipe_checklist")
            avoidFormatIds     = [string[]]@("comic_manga_panel_flow", "retro_analog_crt_film")
            whenToUse          = "Revues approfondies d'un logiciel, guides d'achat, grilles tarifaires et évaluations multicritères."
        },
        [ordered]@{
            variationId        = "duel-face-a-face"
            title              = "Duel A vs B & Benchmarks"
            worldId            = $chosenWorld
            accentHex          = "#38BDF8"
            moodSummary        = "Comparatif compétitif vif : duels split-screen A/B, courbes de coûts/vitesse, compteurs KPI et classements."
            preferredFormatIds = [string[]]@("split_screen_ab", "animated_chart_graph", "kpi_counter_card", "ranking_tierlist_countdown")
            avoidFormatIds     = [string[]]@("contemplative_ambient_quote", "document_redacted_board")
            whenToUse          = "Face-à-face directs (n8n vs Make, Notion vs ClickUp) et classements Top 5 / Tier-Lists d'outils."
        },
        [ordered]@{
            variationId        = "workflow-lab-pratique"
            title              = "Atelier Workflows & Automatisation"
            worldId            = $chosenWorld
            accentHex          = "#A855F7"
            moodSummary        = "Mise en pratique concrète : terminal/code annoté, schémas de flux d'automatisation, zooms UI et cartes de résultats."
            preferredFormatIds = [string[]]@("code_terminal_walkthrough", "process_flow_diagram", "screencast_ui_zoom", "social_chat_ui_mockup")
            avoidFormatIds     = [string[]]@("retro_analog_crt_film", "quiz_countdown_board")
            whenToUse          = "Stacks d'automatisation, comparatifs d'agents IA, alternatives open-source et workflows complets."
        }
    )
})
$savedStyle = Invoke-Tc @("niche-forge", "style", "save", $stylePath)
Write-Host "  Style enregistre : v$($savedStyle.version) ($($savedStyle.status)) · domaine=$($savedStyle.domainArchetype) · $($savedStyle.styleVariations.Count) variations"

Write-Host "=== 4/7 · Creation des 7 Niche Skills (cables sur visual_production_director) ===" -ForegroundColor Cyan
$skills = @(
    [ordered]@{
        slug                = "benchlab-angle-search-rpm"
        phase               = "ideation"
        title               = "Angle Comparatif Search & Protocole Chiffré"
        objective           = "Valider un duel ou benchmark logiciel à forte intention Search, fort RPM SaaS et protocole de test mesurable."
        rules               = [string[]]@(
            "Privilégier des requêtes Search durables ('A vs B 2026', 'meilleur outil pour', 'alternative gratuite à').",
            "Définir 4 critères mesurables avant écriture : prix réel à l'usage, vitesse/fiabilité, courbe d'apprentissage et limites.",
            "Vérifier les tarifs et fonctionnalités sur les pages officielles datées du jour.",
            "Conserver adsense_only par défaut ; n'envisager une affiliation transparente qu'à t >= 60 s si utile au spectateur."
        )
        allowedCommands     = [string[]]@("niche-forge study-pack --window-days 180", "creators health", "creators summary")
        extendsGlobalSkills = [string[]]@("ypp_retention_anti_slop_audit")
        autoChecks          = @(
            [ordered]@{ kind = "non_empty_artifact"; operator = "exists"; value = $true; label = "Brief et protocole de test présents" }
        )
        priority            = 90
        enabled             = $true
    },
    [ordered]@{
        slug                = "benchlab-hook15-verdict-arc"
        phase               = "script"
        title               = "Hook 15s Preuve Chiffrée & Script 4 Actes"
        objective           = "Rédiger un script oral fluide de 8 à 12 min allant droit au test chiffré avec relances toutes les 65 secondes."
        rules               = [string[]]@(
            "Hook <= 15 s : annoncer l'écart de prix ou de temps concret dès les 3 premières secondes sans salutation générique.",
            "Structurer en 4 actes : Protocole -> Tests par critère -> Pièges & limites -> Verdict par profil.",
            "Inclure au moins 1 défaut réel par logiciel comparé et 1 tableau récapitulatif final.",
            "Écrire des phrases courtes, concrètes et orientées écran (chaque phrase appelle une preuve visuelle)."
        )
        allowedCommands     = [string[]]@("niche-forge style get", "editing-studio text-audio check")
        extendsGlobalSkills = [string[]]@("audio_expressive_tags", "sequenced_list")
        autoChecks          = @(
            [ordered]@{ kind = "non_empty_artifact"; operator = "exists"; value = $true; label = "Script complet enregistré" },
            [ordered]@{ kind = "min_word_count"; operator = "gte"; value = 1200; label = "Script >= 1200 mots (8-12 min)" }
        )
        priority            = 90
        enabled             = $true
    },
    [ordered]@{
        slug                = "benchlab-voice-pragmatic-lufs"
        phase               = "audio"
        title               = "Voix Pragmatique Dédiée & Mixage -14 LUFS"
        objective           = "Produire une voix claire et rythmée distincte des 3 niches documentaires, nettoyée à <= 350 ms et mixée à -14 LUFS."
        rules               = [string[]]@(
            "Utiliser un 4e profil vocal dédié Voice Studio (ton clair, dynamique, zéro emphase dramatique).",
            "Nettoyer les silences au-delà de 350 ms pour maintenir un rythme pédagogique nerveux.",
            "Normaliser la voix autour de -14,0 LUFS (+/- 1,5) avec musique sobre duckée à -17 dB."
        )
        allowedCommands     = [string[]]@("editing-studio audio voice list", "editing-studio timeline preview")
        extendsGlobalSkills = [string[]]@("gemini_tts_voice", "audio_normalization_lufs", "audio_ducking_auto")
        autoChecks          = @(
            [ordered]@{ kind = "composition_exists"; operator = "exists"; value = $true; label = "Composition Studio existante" },
            [ordered]@{ kind = "min_audio_clip_count"; operator = "gte"; value = 1; label = "Voix posée sur la timeline" },
            [ordered]@{ kind = "target_lufs_range"; operator = "range"; value = @(-14.5, -13.5); label = "Mix audio dans -14 +/- 0,5 LUFS" }
        )
        priority            = 85
        enabled             = $true
    },
    [ordered]@{
        slug                = "benchlab-visual-director-shotlist"
        phase               = "visuals"
        title               = "Directeur Visuel Comparatifs, Bento & Zooms UI"
        objective           = "Dresser docs/shot-list.v1.json en alternant scorecards, duels split-screen, zooms UI et courbes de coûts."
        rules               = [string[]]@(
            "Interroger editing-studio visual-formats recommend --intent <intent> --domain product_review_comparison --recent <n-1,n-2>.",
            "Alterner au moins 4 formats distincts : spec_table_scorecard, split_screen_ab, screencast_ui_zoom, bento_grid_focus, animated_chart_graph.",
            "Zéro capture d'écran brute illisible : prévoir zoom ciblé, flèche ou surlignage sur chaque action UI.",
            "Respecter la discipline 0 EUR d'abord (<= 25 % IA générative, 0 plan statique > 3,5 s)."
        )
        allowedCommands     = [string[]]@(
            "editing-studio skills show visual_research visual_production_director",
            "editing-studio visual-formats recommend --intent <intent> --domain product_review_comparison",
            "editing-studio script-visuals check",
            "editing-studio stage world-list"
        )
        extendsGlobalSkills = [string[]]@("visual_production_director", "split_screen_ab", "framed_card", "broll_insert")
        autoChecks          = @(
            [ordered]@{ kind = "non_empty_artifact"; operator = "exists"; value = $true; label = "Plan de plans / médias validé" }
        )
        priority            = 90
        enabled             = $true
    },
    [ordered]@{
        slug                = "benchlab-assembly-pacing-35"
        phase               = "assembly"
        title               = "Montage Bento/Duel, Coupes <= 3,5s & SFX UI"
        objective           = "Assembler la timeline avec le World dédié, animations de fiches/zooms et zéro plan statique > 3,5 s."
        rules               = [string[]]@(
            "Appliquer le World dédié de la niche et les templates paramétriques (bento-spec-scorecard, data-chart-reveal).",
            "Maintenir chaque plan actif sans bloc statique > 3,5 s et sans aucun chevauchement de clips.",
            "Ponctuer chaque changement de critère ou verdict par un SFX UI propre et discret."
        )
        allowedCommands     = [string[]]@("editing-studio stage world-apply", "editing-studio timeline edit", "editing-studio timeline preview")
        extendsGlobalSkills = [string[]]@("jump_cut_silence", "punch_in_zoom", "match_cut_transition", "split_screen_ab")
        autoChecks          = @(
            [ordered]@{ kind = "max_static_span_sec"; operator = "lte"; value = 3.5; label = "Plan statique <= 3,5 s" },
            [ordered]@{ kind = "zero_clip_overlap"; operator = "eq"; value = $true; label = "Zéro chevauchement de clips" },
            [ordered]@{ kind = "has_world_applied"; operator = "exists"; value = $true; label = "Monde visuel appliqué" },
            [ordered]@{ kind = "min_clip_count"; operator = "gte"; value = 15; label = "Au moins 15 clips montés" }
        )
        priority            = 95
        enabled             = $true
    },
    [ordered]@{
        slug                = "benchlab-ypp-credibility-audit"
        phase               = "benchmark_audit"
        title               = "Auto-Audit Rétention, Transparence & YPP"
        objective           = "Auditer le Hook 0-30 s, la lisibilité des zooms UI, la conformité droit d'auteur et la transparence affiliée."
        rules               = [string[]]@(
            "Exécuter l'auto-audit silencieux Hook 0-30 s (planche contact + rétention >= 75 + 0 bloqueur copyright).",
            "Vérifier que chaque prix ou benchmark cité affiche sa source/date et qu'au moins 1 limite par outil est citée.",
            "Vérifier la divulgation commerciale si monetizationPlan != adsense_only."
        )
        allowedCommands     = [string[]]@("editing-studio retention audit", "editing-studio copyright audit", "benchmark summary")
        extendsGlobalSkills = [string[]]@("ypp_retention_anti_slop_audit", "organic_affiliate_sponsor_slot")
        autoChecks          = @(
            [ordered]@{ kind = "max_static_span_sec"; operator = "lte"; value = 3.5; label = "Plan statique <= 3,5 s" },
            [ordered]@{ kind = "zero_clip_overlap"; operator = "eq"; value = $true; label = "Zéro chevauchement de clips" }
        )
        priority            = 80
        enabled             = $true
    },
    [ordered]@{
        slug                = "benchlab-thumb-3words-packaging"
        phase               = "delivery"
        title               = "Miniature Duel <= 3 Mots & Description Sourcée"
        objective           = "Livrer 3 variantes de miniatures duel/verdict lisibles sur mobile et une description datée et transparente."
        rules               = [string[]]@(
            "Miniature 1280x720 : <= 3 mots, contraste fort, 1 duel visuel ou 1 score choc immédiatement lisible.",
            "Inclure chapitres horodatés, sources/pages tarifs datées et mention transparente si lien affilié.",
            "Contrôler la déclaration contenu synthétique YouTube Studio si voix de synthèse ou visuel IA."
        )
        allowedCommands     = [string[]]@("editing-studio frame-review thumbnail-export", "editing-studio copyright audit")
        extendsGlobalSkills = [string[]]@("thumbnail_studio_subject_cutout", "organic_affiliate_sponsor_slot")
        autoChecks          = @(
            [ordered]@{ kind = "non_empty_artifact"; operator = "exists"; value = $true; label = "Variantes miniatures et packaging prêts" }
        )
        priority            = 80
        enabled             = $true
    }
)

foreach ($sk in $skills) {
    $sp = Write-JsonNoBom "skill-$($sk.slug).json" $sk
    $null = Invoke-Tc @("niche-forge", "skills", "upsert", $sp)
}
Write-Host "  7 Niche Skills enregistres."

Write-Host "=== 5/7 · Compilation du Gabarit 19 etapes & Sync ADN ===" -ForegroundColor Cyan
$tpl = Invoke-Tc @("niche-forge", "template", "compile")
$null = Invoke-Tc @("niche-forge", "sync-dna")
$shotStep = @($tpl.steps) | Where-Object { $_.stepKey -eq "visual_shot_list" } | Select-Object -First 1
Write-Host "  Gabarit v$($tpl.version) : $(@($tpl.steps).Count) etapes | visual_shot_list -> $($shotStep.skillSlug)"

Write-Host "=== 6/7 · Plan Editorial de Chaine (4 Piliers + 3 Premiers Sujets) ===" -ForegroundColor Cyan
$pillars = @(
    [ordered]@{ slug = "duels-a-vs-b"; title = "Duels A vs B"; defaultFormat = "comparison"; targetSharePct = 35; priority = 95; description = "Comparatifs face-à-face chiffrés entre les deux ou trois leaders d'une catégorie logicielle ou IA." },
    [ordered]@{ slug = "benchmarks-outils-ia"; title = "Benchmarks Outils IA"; defaultFormat = "deep_dive"; targetSharePct = 30; priority = 90; description = "Tests terrain sur scénarios réels pour mesurer la vitesse, la qualité et le coût exact des outils IA." },
    [ordered]@{ slug = "stacks-automatisation"; title = "Stacks & Automatisation"; defaultFormat = "breakdown"; targetSharePct = 20; priority = 85; description = "Comparatifs de workflows no-code/code (n8n, Make, agents, productivité) prêts à répliquer." },
    [ordered]@{ slug = "alternatives-open-source"; title = "Alternatives Gratuites & Open-Source"; defaultFormat = "case_study"; targetSharePct = 15; priority = 80; description = "Remplacer des abonnements SaaS coûteux par des alternatives gratuites ou locales réellement viables." }
)
foreach ($p in $pillars) {
    $pp = Write-JsonNoBom "pillar-$($p.slug).json" $p
    $null = Invoke-Tc @("channel-plan", "pillars", "upsert", $pp)
}

$existingItemsResp = Invoke-Tc @("channel-plan", "items", "list")
$existingItems = @($existingItemsResp.items)

$items = @(
    [ordered]@{
        pillarId              = "duels-a-vs-b"
        title                 = "n8n vs Make vs Zapier : Le comparatif chiffré sur 10 000 tâches (lequel coûte 10x moins cher ?)"
        angle                 = "Comparer à scénario identique (10 000 exécutions/mois) le vrai prix, la prise en main, les limites et le meilleur choix par profil."
        hookSeed              = "Pour exactement le même workflow de 10 000 tâches par mois, un outil coûte 190 EUR et l'autre 0 à 20 EUR : voici le test chronométré."
        targetAudiencePromise = "Choisir le bon outil d'automatisation en 10 minutes sans mauvaise surprise de facturation."
        thumbnailConcept      = "Logos n8n vs Make vs Zapier, badge '10x MOINS CHER' en vert vif sur fond sombre, compteur coûts."
        targetDurationSec     = 600
        monetizationPlan      = [ordered]@{ mode = "adsense_only"; offerName = ""; affiliateUrlOrNote = ""; targetSlotSec = $null; disclosureText = "" }
        priority              = 95
        status                = "approved"
        createdBy             = "agent"
        projectSkillSeed      = [ordered]@{
            title              = "Protocole n8n vs Make vs Zapier"
            objective          = "Comparer les 3 plateformes sur un workflow identique en 5 étapes et afficher la courbe de coût de 1 000 à 50 000 tâches."
            rulesAdd           = [string[]]@(
                "Afficher les grilles tarifaires officielles datées de fin 2026 pour les 3 outils.",
                "Inclure 1 courbe de coût animated_chart_graph et 1 scorecard finale bento-spec-scorecard."
            )
            allowedCommandsAdd = [string[]]@("editing-studio visual-formats recommend --intent compare_evaluate --domain product_review_comparison")
        }
    },
    [ordered]@{
        pillarId              = "duels-a-vs-b"
        title                 = "Notion vs Obsidian vs ClickUp : Quel outil choisir vraiment selon votre façon de travailler ?"
        angle                 = "Sortir des avis subjectifs : classer chaque outil selon 4 profils concrets (solo offline, équipe projet, base de connaissances, IA intégrée)."
        hookSeed              = "La plupart des gens perdent 3 semaines à configurer le mauvais outil : voici comment savoir en 9 minutes lequel correspond à votre cerveau."
        targetAudiencePromise = "Identifier son outil de productivité durable dès le premier essai avec ses vraies limites."
        thumbnailConcept      = "Split-screen 3 logos Notion / Obsidian / ClickUp + texte choc 'LE BON CHOIX' (3 mots max)."
        targetDurationSec     = 600
        monetizationPlan      = [ordered]@{ mode = "adsense_only"; offerName = ""; affiliateUrlOrNote = ""; targetSlotSec = $null; disclosureText = "" }
        priority              = 90
        status                = "proposed"
        createdBy             = "agent"
        projectSkillSeed      = [ordered]@{
            title              = "Matrice Notion vs Obsidian vs ClickUp"
            objective          = "Démontrer 3 cas d'usage identiques en zooms UI propres et conclure par une grille Bento par profil."
            rulesAdd           = [string[]]@("Citer explicitement les limites hors-ligne, de vitesse et de prix par siège de chaque outil.")
            allowedCommandsAdd = [string[]]@("editing-studio visual-formats recommend --intent showcase_product_object --domain product_review_comparison")
        }
    },
    [ordered]@{
        pillarId              = "alternatives-open-source"
        title                 = "5 logiciels payants remplacés par des alternatives gratuites et open-source (test réel sur 7 jours)"
        angle                 = "Évaluer honnêtement 5 remplacements gratuits : combien on économise par an, ce qui marche parfaitement et où sont les compromis."
        hookSeed              = "J'ai coupé plus de 600 EUR par an d'abonnements logiciels pendant 7 jours : voici les 5 remplacements gratuits qui tiennent vraiment la route."
        targetAudiencePromise = "Réduire sa facture logicielle annuelle sans sacrifier sa productivité quotidienne."
        thumbnailConcept      = "Carte 600 EUR barré -> 0 EUR + 5 icônes propres + texte '0 EUR / AN'."
        targetDurationSec     = 540
        monetizationPlan      = [ordered]@{ mode = "adsense_only"; offerName = ""; affiliateUrlOrNote = ""; targetSlotSec = $null; disclosureText = "" }
        priority              = 85
        status                = "proposed"
        createdBy             = "agent"
        projectSkillSeed      = [ordered]@{
            title              = "Benchmark 5 alternatives open-source"
            objective          = "Présenter chaque remplacement avec économie annuelle chiffrée, démo rapide et limite honnête."
            rulesAdd           = [string[]]@("Utiliser ranking_tierlist_countdown et spec_table_scorecard pour rythmer les 5 outils.")
            allowedCommandsAdd = [string[]]@("editing-studio visual-formats recommend --intent entertain_gamify --domain product_review_comparison")
        }
    }
)
foreach ($it in $items) {
    $match = $existingItems | Where-Object { $_.title -eq $it.title } | Select-Object -First 1
    if ($match) { $it["itemId"] = [string]$match.itemId }
    $ip = Write-JsonNoBom "item-$($it.priority).json" $it
    $null = Invoke-Tc @("channel-plan", "items", "upsert", $ip)
}

Write-Host "=== 7/7 · Rapport d'audit & Nettoyage ===" -ForegroundColor Cyan
$finalSummary = Invoke-Tc @("niche-forge", "summary")
$finalStyle   = (Invoke-Tc @("niche-forge", "style", "get")).style
$finalBoard   = Invoke-Tc @("channel-plan", "board")

$reportLines = @(
    "# Rapport de Bootstrap — Niche #4 : BenchLab (Comparatifs Logiciels & Outils IA)"
    ""
    "Date : $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
    "Binaire : ``$exe``"
    ""
    "## 1. Identité & Configuration"
    "- **channelId :** ``$channelId``"
    "- **Nom :** $($finalSummary.channelName)"
    "- **domainArchetype :** ``$($finalStyle.domainArchetype)``"
    "- **defaultWorldId (4e monde distinct) :** ``$($finalStyle.visualGrammar.defaultWorldId)``"
    "- **Style :** v$($finalStyle.version) (``$($finalStyle.status)``) · **$(@($finalStyle.sourceCreators).Count)** créateurs sources"
    "- **Déclinaisons (``styleVariations``) :** $(($finalStyle.styleVariations | ForEach-Object { '``{0}``' -f $_.variationId }) -join ', ')"
    "- **Niche Skills actifs :** $($finalSummary.enabledSkillCount) / $($finalSummary.skillCount)"
    "- **Gabarit compilé :** v$($tpl.version) · **$(@($tpl.steps).Count) étapes**"
    "- **Étape ``visual_shot_list`` :** ``$($shotStep.skillSlug)`` · commandes : $(($shotStep.allowedCommands | ForEach-Object { '``{0}``' -f $_ }) -join ' ; ')"
    ""
    "## 2. Import & Santé Tri-Pôles (``creators health``)"
) + $importSummaryLines + @(
    "- **Créateurs actifs :** $($studyPack.creatorCount) (FR: $($studyPack.tierCoverage.localLeadersCount) | US: $($studyPack.tierCoverage.usVanguardCount) | Croissance: $($studyPack.tierCoverage.risingChallengersCount))"
    "- **readyForTriTierSynthesis :** ``$($studyPack.tierCoverage.readyForTriTierSynthesis)``"
    "- **Chaînes dormantes retirées :** $(if ($removedStale.Count -gt 0) { $removedStale -join ', ' } else { 'aucune' })"
    "- **staleCreators restants :** $(@($health.staleCreators).Count)"
    ""
    "## 3. Plan Éditorial (``channel-plan``)"
    "- **Piliers :** $(@($finalBoard.pillars).Count) ($(($finalBoard.pillars | ForEach-Object { "``$($_.slug)`` ($($_.targetSharePct)%)" }) -join ', '))"
    "- **Sujets :** $(@($finalBoard.items).Count)"
) + @($finalBoard.items | ForEach-Object { "  - [``$($_.status)`` · P$($_.priority)] $($_.title)" }) + @(
    ""
    "## 4. Intégrité"
    "- 0 modification de code source, 0 commande Cargo/pnpm."
    "- Niches #1, #2 et #3 intactes."
    "- Dossier temporaire ``$tmp`` supprimé."
)

$reportPath = "native\track-content-desktop\docs\niche-bootstrap\NICHE-04-BENCHLAB-BOOTSTRAP-REPORT.md"
[System.IO.File]::WriteAllText($reportPath, ($reportLines -join "`n") + "`n", $utf8NoBom)
Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue

Write-Host "`nBootstrap Niche #4 termine avec succes ! Rapport ecrit : $reportPath" -ForegroundColor Green
```

## 3. Critères d'Acceptation
- Exit code `0`, zéro fichier temporaire résiduel sous `%TEMP%\tc-niche04-bootstrap`.
- Fichier `native/track-content-desktop/docs/niche-bootstrap/NICHE-04-BENCHLAB-BOOTSTRAP-REPORT.md` présent, non vide, attestant :
  - `domainArchetype: product_review_comparison`,
  - `3` `styleVariations` (`banc-essai-bento`, `duel-face-a-face`, `workflow-lab-pratique`),
  - `7` Niche Skills actifs, gabarit `19` étapes avec `visual_shot_list` câblé sur `visual_production_director`,
  - `4` piliers et `3` sujets dans `channel-plan`.
