//! Catalogue déclaratif SSOT des 14 services externes, regroupés en 4 groupes métier,
//! avec guides `?` étape par étape et liste blanche stricte des URL officielles.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceCategory {
    GoogleYoutube,
    AiMedia,
    VaultBackup,
    FreeMedia,
}

impl ServiceCategory {
    pub const fn id(self) -> &'static str {
        match self {
            Self::GoogleYoutube => "google_youtube",
            Self::AiMedia => "ai_media",
            Self::VaultBackup => "vault_backup",
            Self::FreeMedia => "free_media",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::GoogleYoutube => "Comptes Google & YouTube",
            Self::AiMedia => "IA Voix, Sous-titres & Visuels",
            Self::VaultBackup => "Coffre Cloud & Sauvegardes",
            Self::FreeMedia => "Médias & B-roll libres",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuideDetails {
    pub url: &'static str,
    pub url_label: &'static str,
    pub steps: &'static [&'static str],
    pub security_tip: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthSetupGuide {
    pub url: &'static str,
    pub url_label: &'static str,
    pub steps: &'static [&'static str],
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceGuide {
    pub id: &'static str,
    pub label: &'static str,
    pub category: ServiceCategory,
    pub category_label: &'static str,
    pub used_by: &'static [&'static str],
    pub auth_modes: &'static [&'static str],
    pub zero_cost_note: &'static str,
    pub shared_note: Option<&'static str>,
    pub guide: GuideDetails,
    pub oauth_setup_guide: Option<OAuthSetupGuide>,
}

pub const ALL_SERVICE_GUIDES: &[ServiceGuide] = &[
    // --- Groupe 1 : Comptes Google & YouTube ---
    ServiceGuide {
        id: "google_drive",
        label: "Google Drive",
        category: ServiceCategory::GoogleYoutube,
        category_label: ServiceCategory::GoogleYoutube.label(),
        used_by: &["Synchronisation projets", "Pont Gemini"],
        auth_modes: &["oauth2_pkce"],
        zero_cost_note: "0 € · Sans carte (15 Go inclus)",
        shared_note: Some("Le fichier client_secret_*.json importé ici est aussi réutilisé pour YouTube OAuth."),
        guide: GuideDetails {
            url: "https://console.cloud.google.com/apis/credentials",
            url_label: "Ouvrir Google Cloud Credentials",
            steps: &[
                "Créer ou sélectionner un projet Google Cloud et activer « Google Drive API ».",
                "Aller dans Identifiants → + Créer des identifiants → ID client OAuth → Application de bureau.",
                "Télécharger le fichier JSON (client_secret_*.json) et l'importer via le bouton dédié ici.",
                "Cliquer « Connecter mon compte Google » puis valider dans le navigateur système.",
            ],
            security_tip: "Choisir impérativement le type « Application de bureau » (jamais Application Web). Aucune facturation n'est requise.",
        },
        oauth_setup_guide: None,
    },
    ServiceGuide {
        id: "youtube",
        label: "YouTube Data v3",
        category: ServiceCategory::GoogleYoutube,
        category_label: ServiceCategory::GoogleYoutube.label(),
        used_by: &["Hub Créateurs", "Radar & Découverte"],
        auth_modes: &["oauth2_pkce", "api_key"],
        zero_cost_note: "0 € · Sans carte (10 000 unités/j)",
        shared_note: Some("Réutilise le client Google Desktop importé pour Google Drive en mode OAuth (lecture seule)."),
        guide: GuideDetails {
            url: "https://console.cloud.google.com/apis/library/youtube.googleapis.com",
            url_label: "Ouvrir YouTube Data API v3",
            steps: &[
                "Activer « YouTube Data API v3 » dans le même projet Google Cloud que Google Drive.",
                "Option OAuth (recommandée) : revenir ici et cliquer « Se connecter avec Google » (scope youtube.readonly uniquement).",
                "Option Clé API : aller dans Identifiants → + Créer → Clé API.",
                "Restreindre la clé à « YouTube Data API v3 », la copier et la coller ici.",
            ],
            security_tip: "Le mode OAuth n'utilise que youtube.readonly : aucune modification ni publication sur votre chaîne.",
        },
        oauth_setup_guide: Some(OAuthSetupGuide {
            url: "https://console.cloud.google.com/apis/credentials",
            url_label: "Ouvrir Google Cloud Credentials",
            steps: &[
                "Importer un client « Application de bureau » depuis la carte Google Drive.",
                "Activer YouTube Data API v3 dans ce même projet Cloud.",
                "Revenir ici pour lancer la connexion OAuth en un clic.",
            ],
        }),
    },
    ServiceGuide {
        id: "google_flow",
        label: "Google Flow (CEF)",
        category: ServiceCategory::GoogleYoutube,
        category_label: ServiceCategory::GoogleYoutube.label(),
        used_by: &["Frame & Design", "Nano Banana 3"],
        auth_modes: &["cef_session"],
        zero_cost_note: "0 € · Sans carte (20 img/j + upscales 2K)",
        shared_note: None,
        guide: GuideDetails {
            url: "https://labs.google/fx/tools/flow",
            url_label: "Ouvrir Google Flow",
            steps: &[
                "Cliquer « Ouvrir dans le navigateur intégré » depuis cette carte.",
                "Se connecter à votre compte Google directement dans l'onglet intégré.",
                "La session reste persistante entre les lancements : aucune clé API à copier.",
            ],
            security_tip: "Utilisez de préférence un navigateur intégré dédié ; aucun jeton n'est stocké dans SQLite.",
        },
        oauth_setup_guide: None,
    },
    // --- Groupe 2 : IA Voix, Sous-titres & Visuels ---
    ServiceGuide {
        id: "gemini",
        label: "Google AI Studio (Gemini)",
        category: ServiceCategory::AiMedia,
        category_label: ServiceCategory::AiMedia.label(),
        used_by: &["Voix TTS", "Légendes STT", "Frame Vision"],
        auth_modes: &["api_key"],
        zero_cost_note: "0 € · Sans carte (Free Tier)",
        shared_note: Some("Clé partagée automatiquement avec Voice Studio, Légendes STT et Frame Studio."),
        guide: GuideDetails {
            url: "https://aistudio.google.com/apikey",
            url_label: "Ouvrir Google AI Studio API Keys",
            steps: &[
                "Ouvrir Google AI Studio et se connecter avec un compte Google.",
                "Cliquer « Create API key » (ou « Get API key »).",
                "Sélectionner un projet SANS compte de facturation (offre gratuite 0 €).",
                "Copier la clé (AIza...) et la coller ici.",
            ],
            security_tip: "Ne liez pas de carte bancaire au projet : en offre gratuite, Google peut réutiliser les requêtes (préférez le mode Privé ZDR Groq pour les voix sensibles).",
        },
        oauth_setup_guide: None,
    },
    ServiceGuide {
        id: "groq",
        label: "Groq",
        category: ServiceCategory::AiMedia,
        category_label: ServiceCategory::AiMedia.label(),
        used_by: &["Légendes STT (Whisper Turbo)", "Mode Privé ZDR"],
        auth_modes: &["api_key"],
        zero_cost_note: "0 € · Sans carte (2 h audio/j · ZDR)",
        shared_note: None,
        guide: GuideDetails {
            url: "https://console.groq.com/keys",
            url_label: "Ouvrir Groq API Keys",
            steps: &[
                "Créer un compte gratuit sans carte et ouvrir la section « API Keys ».",
                "Cliquer « Create API Key », la nommer puis copier la clé (gsk_...).",
                "Recommandé (mode Privé) : ouvrir Settings → Data Controls et activer « Zero Data Retention (ZDR) ».",
                "Coller la clé ici et enregistrer.",
            ],
            security_tip: "La clé n'est affichée qu'une fois sur Groq ; elle est enregistrée uniquement dans Windows Keyring.",
        },
        oauth_setup_guide: None,
    },
    ServiceGuide {
        id: "cloudflare",
        label: "Cloudflare",
        category: ServiceCategory::AiMedia,
        category_label: ServiceCategory::AiMedia.label(),
        used_by: &["Légendes STT (repli)", "Fonds Flux", "Index Edge D1"],
        auth_modes: &["api_key"],
        zero_cost_note: "0 € · Sans carte (10 000 Neurons/j)",
        shared_note: Some("Clé Workers AI partagée entre Légendes STT et Fonds Flux (3 000 Neurons réservés au STT)."),
        guide: GuideDetails {
            url: "https://dash.cloudflare.com/profile/api-tokens",
            url_label: "Ouvrir Cloudflare API Tokens",
            steps: &[
                "Créer un compte Cloudflare gratuit SANS ajouter de carte bancaire (ne pas activer R2).",
                "Relever l'« Account ID » (colonne de droite ou URL du tableau de bord).",
                "Dans API Tokens → Create Token → Custom token, ajouter « Account · Workers AI · Read/Run ».",
                "Copier le jeton et renseigner Account ID + API Token ici (+ URL *.workers.dev et EDGE_ADMIN_TOKEN pour D1 si déployé).",
            ],
            security_tip: "N'activez jamais R2 (carte requise). Limitez le jeton à la seule permission Workers AI.",
        },
        oauth_setup_guide: None,
    },
    ServiceGuide {
        id: "poof",
        label: "Poof API",
        category: ServiceCategory::AiMedia,
        category_label: ServiceCategory::AiMedia.label(),
        used_by: &["Frame & Design", "Détourage 1-clic (opt-in)"],
        auth_modes: &["api_key"],
        zero_cost_note: "0 € · Sans carte (100 détourages/mois)",
        shared_note: None,
        guide: GuideDetails {
            url: "https://poof.bg/",
            url_label: "Ouvrir Poof API",
            steps: &[
                "Créer un compte gratuit sur poof.bg (sans carte bancaire).",
                "Ouvrir l'espace développeur / tableau de bord API.",
                "Générer une clé API, la copier et la coller ici.",
                "Vérifier les conditions commerciales Poof avant un usage YouTube monétisé.",
            ],
            security_tip: "Service strictement optionnel : l'image envoyée est traitée sur les serveurs Poof.",
        },
        oauth_setup_guide: None,
    },
    ServiceGuide {
        id: "cloudinary",
        label: "Cloudinary",
        category: ServiceCategory::AiMedia,
        category_label: ServiceCategory::AiMedia.label(),
        used_by: &["Frame & Design", "Détourage IA (~250/mois)", "Restauration & Fond IA"],
        auth_modes: &["api_key"],
        zero_cost_note: "0 € · Sans carte (25 crédits / 30 j · commercial OK)",
        shared_note: None,
        guide: GuideDetails {
            url: "https://console.cloudinary.com/settings/api-keys",
            url_label: "Ouvrir Cloudinary API Keys",
            steps: &[
                "Créer un compte Cloudinary gratuit (sans carte bancaire).",
                "Ouvrir Settings → API Keys (en bas à gauche de la console).",
                "Relever ton Cloud Name (en haut), puis copier API Key et API Secret.",
                "Coller les 3 valeurs ici : chaque image envoyée est supprimée aussitôt après traitement (0 Mo stocké).",
            ],
            security_tip: "L'API Secret donne accès à tout le compte : il reste dans Windows Keyring et n'est jamais placé dans une URL.",
        },
        oauth_setup_guide: None,
    },
    ServiceGuide {
        id: "imagekit",
        label: "ImageKit",
        category: ServiceCategory::AiMedia,
        category_label: ServiceCategory::AiMedia.label(),
        used_by: &["Frame & Design", "Upscale Archives (130/mois)", "Détourage Repli (65/mois)"],
        auth_modes: &["api_key"],
        zero_cost_note: "0 € · Sans carte (650 Extension Units / mois · plafond dur)",
        shared_note: None,
        guide: GuideDetails {
            url: "https://imagekit.io/dashboard/developer/api-keys",
            url_label: "Ouvrir ImageKit API Keys",
            steps: &[
                "Créer un compte ImageKit Forever Free (sans carte bancaire).",
                "Ouvrir Developer options → API Keys.",
                "Copier ton URL-endpoint (https://ik.imagekit.io/...) et ta Private Key (private_...).",
                "Coller les 2 valeurs ici : chaque image traitée est supprimée aussitôt du DAM (0 Mo stocké).",
            ],
            security_tip: "Copier la Private Key, pas la Public Key. Elle reste dans Windows Keyring et n'est jamais placée dans une URL.",
        },
        oauth_setup_guide: None,
    },
    // --- Groupe 3 : Coffre Cloud & Sauvegardes ---
    ServiceGuide {
        id: "hf",
        label: "Hugging Face",
        category: ServiceCategory::VaultBackup,
        category_label: ServiceCategory::VaultBackup.label(),
        used_by: &["Coffre Cloud (100 Go privés)"],
        auth_modes: &["oauth2_pkce", "api_key"],
        zero_cost_note: "0 € · Sans carte (100 Go privés)",
        shared_note: None,
        guide: GuideDetails {
            url: "https://huggingface.co/settings/tokens/new?tokenType=fineGrained",
            url_label: "Créer un jeton Fine-grained HF",
            steps: &[
                "Ouvrir Access Tokens → Create new token (type Fine-grained).",
                "Cocher uniquement la lecture sur votre bucket/dataset privé.",
                "Créer le jeton, le copier (hf_...) et le coller directement ici (recommandé, 3 clics).",
                "Alternative avancée : renseigner le Client ID d'une OAuth App publique Hugging Face pour utiliser OAuth navigateur.",
            ],
            security_tip: "Privilégiez un jeton Fine-grained en lecture seule, limité au seul dépôt/dataset du Coffre.",
        },
        oauth_setup_guide: Some(OAuthSetupGuide {
            url: "https://huggingface.co/settings/applications",
            url_label: "Ouvrir Applications OAuth HF",
            steps: &[
                "Créer une OAuth App publique (scopes : openid, profile, read-repos).",
                "Autoriser la redirection locale http://127.0.0.1/oauth2/callback (ou port local).",
                "Copier le Client ID public ici puis cliquer « Connecter Hugging Face ».",
            ],
        }),
    },
    ServiceGuide {
        id: "github",
        label: "GitHub Releases",
        category: ServiceCategory::VaultBackup,
        category_label: ServiceCategory::VaultBackup.label(),
        used_by: &["Coffre Cloud (packs privés < 2 Gio)"],
        auth_modes: &["oauth2_device", "api_key"],
        zero_cost_note: "0 € · Sans carte (fichiers < 2 Gio)",
        shared_note: None,
        guide: GuideDetails {
            url: "https://github.com/settings/personal-access-tokens/new",
            url_label: "Créer un jeton Fine-grained GitHub",
            steps: &[
                "Ouvrir Fine-grained personal access tokens sur GitHub.",
                "Sélectionner uniquement le dépôt contenant vos packs privés.",
                "Dans Repository permissions, régler « Contents : Read-only ».",
                "Générer le jeton et le coller ici (recommandé, 3 clics), ou utiliser le Device Flow OAuth si un Client ID est renseigné.",
            ],
            security_tip: "N'accordez aucune permission d'écriture : seule la lecture des Releases est nécessaire.",
        },
        oauth_setup_guide: Some(OAuthSetupGuide {
            url: "https://github.com/settings/developers",
            url_label: "Ouvrir GitHub Developer Settings",
            steps: &[
                "Aller dans OAuth Apps → New OAuth App.",
                "Cocher impérativement « Enable Device Flow » (aucun client_secret requis).",
                "Copier le Client ID public ici puis cliquer « Connecter GitHub ».",
            ],
        }),
    },
    ServiceGuide {
        id: "b2",
        label: "Backblaze B2",
        category: ServiceCategory::VaultBackup,
        category_label: ServiceCategory::VaultBackup.label(),
        used_by: &["Sauvegardes SQLite (10 Go)"],
        auth_modes: &["api_key"],
        zero_cost_note: "0 € · Sans carte (10 Go · 1 Go/j)",
        shared_note: None,
        guide: GuideDetails {
            url: "https://secure.backblaze.com/b2_buckets.htm",
            url_label: "Ouvrir Backblaze B2 Buckets",
            steps: &[
                "Créer un compte gratuit sans carte et créer un bucket PRIVÉ (jamais public).",
                "Relever son Bucket ID et vérifier dans « Caps & Alerts » les plafonds gratuits (10 Go / 1 Go/j).",
                "Aller dans Application Keys → Add a New Application Key restreinte à ce seul bucket (Read and Write).",
                "Copier keyID et applicationKey (affichée une seule fois !) et renseigner les 3 champs ici.",
            ],
            security_tip: "L'applicationKey n'est montrée qu'une fois à la création : confirmez toujours avant d'effacer vos clés B2.",
        },
        oauth_setup_guide: None,
    },
    // --- Groupe 4 : Médias & B-roll libres ---
    ServiceGuide {
        id: "pexels",
        label: "Pexels",
        category: ServiceCategory::FreeMedia,
        category_label: ServiceCategory::FreeMedia.label(),
        used_by: &["Recherche B-roll", "Photos libres"],
        auth_modes: &["api_key"],
        zero_cost_note: "0 € · Sans carte (quota API gratuit)",
        shared_note: None,
        guide: GuideDetails {
            url: "https://www.pexels.com/api/",
            url_label: "Ouvrir Pexels API",
            steps: &[
                "Créer un compte Pexels gratuit et ouvrir la page Pexels API.",
                "Cliquer « Request API Access » (validation quasi immédiate).",
                "Copier la clé API affichée et la coller ici.",
            ],
            security_tip: "Clé stockée dans Windows Keyring, utilisée uniquement pour vos recherches et téléchargements B-roll.",
        },
        oauth_setup_guide: None,
    },
    ServiceGuide {
        id: "pixabay",
        label: "Pixabay",
        category: ServiceCategory::FreeMedia,
        category_label: ServiceCategory::FreeMedia.label(),
        used_by: &["Recherche B-roll", "Images & sons libres"],
        auth_modes: &["api_key"],
        zero_cost_note: "0 € · Sans carte (quota API gratuit)",
        shared_note: None,
        guide: GuideDetails {
            url: "https://pixabay.com/api/docs/",
            url_label: "Ouvrir Pixabay API Docs",
            steps: &[
                "Se connecter sur Pixabay puis ouvrir la page API Documentation.",
                "Faire défiler jusqu'à la section « Parameters ».",
                "Votre clé personnelle s'affiche directement à côté de « key » : la copier et la coller ici.",
            ],
            security_tip: "Ne partagez pas vos captures de la section Parameters : la clé API y est visible en clair.",
        },
        oauth_setup_guide: None,
    },
];

/// Retourne la fiche de guide d'un service canonique connu.
pub fn find_guide(service_id: &str) -> Option<&'static ServiceGuide> {
    let id = service_id.trim();
    ALL_SERVICE_GUIDES.iter().find(|entry| entry.id == id)
}

/// Résout l'URL officielle whitelistée d'un service pour une cible donnée (`guide`, `oauth_setup`, `device`).
/// Refuse tout identifiant inconnu, URL brute ou cible non autorisée.
pub fn whitelist_guide_url_for_target(service_id: &str, target: &str) -> Result<&'static str, String> {
    let trimmed = service_id.trim();
    if trimmed.is_empty() {
        return Err("L'identifiant du service est requis.".to_owned());
    }
    if trimmed.contains("://") {
        return Err(
            "Les URL arbitraires sont interdites : indiquez uniquement un identifiant de service connu."
                .to_owned(),
        );
    }
    let guide = find_guide(trimmed).ok_or_else(|| format!("Service inconnu : « {trimmed} »."))?;
    match target.trim() {
        "" | "guide" => Ok(guide.guide.url),
        "oauth_setup" => guide
            .oauth_setup_guide
            .as_ref()
            .map(|setup| setup.url)
            .ok_or_else(|| format!("Le service « {trimmed} » n'a pas de guide OAuth.")),
        "device" => match trimmed {
            "github" => Ok("https://github.com/login/device"),
            _ => Err(format!(
                "La cible « device » n'est prise en charge que pour github (reçu : « {trimmed} »)."
            )),
        },
        other => Err(format!(
            "Cible d'ouverture inconnue : « {other} » (attendu : guide, oauth_setup ou device)."
        )),
    }
}

/// Résout l'URL officielle whitelistée principale d'un service (`target = "guide"`).
#[cfg(test)]
pub fn whitelist_guide_url(service_id: &str) -> Result<&'static str, String> {
    whitelist_guide_url_for_target(service_id, "guide")
}
