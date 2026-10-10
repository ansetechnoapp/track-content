use super::PROVIDERS;
use crate::storage::Database;
use eframe::egui;
use serde::{Deserialize, Serialize};

const SETTING_KEY: &str = "sites_favorites_v1";
const MAX_FAVORITES: usize = 100;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct FavoriteSite {
    pub id: String,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FavoriteSettings {
    schema_version: u32,
    favorites: Vec<FavoriteSite>,
}

#[derive(Default)]
pub struct FavoritesOutcome {
    pub open_url: Option<String>,
    pub changed: bool,
    pub message: Option<String>,
}

#[derive(Default)]
pub struct FavoritesManager {
    favorites: Vec<FavoriteSite>,
    loaded: bool,
    load_attempted: bool,
    load_error: Option<String>,
    selected_id: Option<String>,
    manager_open: bool,
    search: String,
    editing_id: Option<String>,
    draft_title: String,
    draft_url: String,
    pending_delete: Option<String>,
}

impl FavoritesManager {
    #[cfg(test)]
    pub(super) fn for_ui_test() -> Self {
        Self {
            favorites: default_favorites(),
            loaded: true,
            ..Self::default()
        }
    }

    #[cfg(windows)]
    pub fn manager_is_open(&self) -> bool {
        self.manager_open
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn prepare_diagnostic_manager_open(&mut self) {
        self.manager_open = true;
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn prepare_diagnostic_unavailable(&mut self) {
        self.manager_open = true;
        self.load_attempted = true;
        self.load_error = Some("Échec de lecture simulé pour le diagnostic visuel.".to_owned());
    }

    pub fn ensure_loaded(&mut self) -> Result<(), String> {
        if self.loaded {
            return Ok(());
        }
        if self.load_attempted {
            return Err(self
                .load_error
                .clone()
                .unwrap_or_else(|| "Le chargement des favoris Sites n’a pas abouti.".to_owned()));
        }

        self.load_attempted = true;
        let result = (|| {
            let mut database = Database::open()?;
            let Some(value) = database.setting_value(SETTING_KEY)? else {
                let favorites = default_favorites();
                let value = serde_json::to_value(FavoriteSettings {
                    schema_version: 1,
                    favorites: favorites.clone(),
                })
                .map_err(|error| format!("Impossible de préparer les favoris Sites : {error}"))?;
                database.set_setting_value(SETTING_KEY, &value)?;
                self.favorites = favorites;
                self.selected_id = self.favorites.first().map(|favorite| favorite.id.clone());
                self.loaded = true;
                return Ok(());
            };

            let settings: FavoriteSettings = serde_json::from_value(value).map_err(|error| {
                format!("Les favoris Sites enregistrés sont illisibles : {error}")
            })?;
            if settings.schema_version != 1 {
                return Err(format!(
                    "Version des favoris Sites non prise en charge : {}.",
                    settings.schema_version
                ));
            }
            validate_favorites(&settings.favorites)?;
            self.favorites = settings.favorites;
            self.selected_id = self.favorites.first().map(|favorite| favorite.id.clone());
            self.loaded = true;
            Ok(())
        })();

        self.load_error = result.as_ref().err().cloned();
        result
    }

    pub fn persist(&self) -> Result<(), String> {
        let mut database = Database::open()?;
        database.set_setting_value(
            SETTING_KEY,
            &serde_json::to_value(FavoriteSettings {
                schema_version: 1,
                favorites: self.favorites.clone(),
            })
            .map_err(|error| format!("Impossible de préparer les favoris Sites : {error}"))?,
        )
    }

    pub fn selected_url(&self) -> Option<String> {
        self.selected_favorite()
            .map(|favorite| favorite.url.clone())
    }

    pub fn render_toolbar(&mut self, ui: &mut egui::Ui, current_url: &str) -> FavoritesOutcome {
        let mut outcome = FavoritesOutcome::default();
        let previous_id = self.selected_id.clone();
        ui.label("Favoris");
        egui::ComboBox::from_id_salt("sites-favorites")
            .selected_text(
                self.selected_id
                    .as_deref()
                    .and_then(|id| self.favorites.iter().find(|favorite| favorite.id == id))
                    .map(|favorite| favorite.title.as_str())
                    .unwrap_or("Choisir un favori"),
            )
            .show_ui(ui, |ui| {
                for favorite in &self.favorites {
                    ui.selectable_value(
                        &mut self.selected_id,
                        Some(favorite.id.clone()),
                        &favorite.title,
                    );
                }
            });
        if self.selected_id != previous_id
            && let Some(url) = self
                .selected_id
                .as_deref()
                .and_then(|id| self.favorites.iter().find(|favorite| favorite.id == id))
                .map(|favorite| favorite.url.clone())
        {
            outcome.open_url = Some(url);
        }
        let add_favorite = ui.add_enabled(self.loaded, egui::Button::new("☆"));
        let add_favorite = add_favorite.on_hover_text(if self.loaded {
            "Ajouter l’adresse courante aux favoris"
        } else {
            "Favoris indisponibles tant qu’ils ne sont pas chargés"
        });
        if add_favorite.clicked() {
            match self.add_current(current_url) {
                Ok(message) => {
                    outcome.changed = message.is_none();
                    outcome.message = message;
                }
                Err(error) => outcome.message = Some(error),
            }
        }
        if ui.button("Gérer").clicked() {
            self.manager_open = true;
        }
        outcome
    }

    pub fn render_manager(&mut self, ctx: &egui::Context, current_url: &str) -> FavoritesOutcome {
        let mut outcome = FavoritesOutcome::default();
        if !self.manager_open {
            return outcome;
        }

        let mut manager_open = self.manager_open;
        egui::Window::new("Gérer les favoris")
            .id(egui::Id::new("sites-favorites-manager"))
            .open(&mut manager_open)
            .default_size(egui::vec2(760.0, 500.0))
            .min_size(egui::vec2(600.0, 360.0))
            .resizable(true)
            .show(ctx, |ui| {
                ui.label("Enregistre tes sites fréquents, renomme-les et réorganise leur ordre d’affichage.");
                if !self.loaded {
                    let warning = crate::ui_theme::warning(ui);
                    ui.colored_label(warning, "Favoris indisponibles");
                    ui.label("Les favoris ne sont pas chargés depuis la base Desktop.");
                    ui.small("Les modifications sont suspendues pour préserver les données enregistrées.");
                    if ui.button("Réessayer le chargement").clicked() {
                        self.load_attempted = false;
                        self.load_error = None;
                    }
                    return;
                }

                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Rechercher un favori…"));
                    if ui.button("+ Nouveau").clicked() {
                        self.editing_id = None;
                        self.draft_title.clear();
                        self.draft_url = current_url.to_owned();
                    }
                });
                ui.separator();
                ui.columns(2, |columns| {
                    columns[0].set_min_width(260.0);
                    egui::ScrollArea::vertical()
                        .id_salt("sites-favorites-list")
                        .max_height(310.0)
                        .show(&mut columns[0], |ui| {
                            let query = self.search.trim().to_lowercase();
                            for favorite in &self.favorites {
                                if !query.is_empty()
                                    && !favorite.title.to_lowercase().contains(&query)
                                    && !favorite.url.to_lowercase().contains(&query)
                                {
                                    continue;
                                }
                                let selected = self.selected_id.as_deref() == Some(&favorite.id);
                                if ui.selectable_label(selected, &favorite.title).clicked() {
                                    self.selected_id = Some(favorite.id.clone());
                                    self.editing_id = Some(favorite.id.clone());
                                    self.draft_title = favorite.title.clone();
                                    self.draft_url = favorite.url.clone();
                                }
                                ui.small(&favorite.url);
                                ui.add_space(4.0);
                            }
                            if self.favorites.is_empty() {
                                ui.small("Aucun favori. Utilise + Nouveau pour en ajouter un.");
                            }
                        });
                    columns[0].horizontal(|ui| {
                        let index = self.selected_index();
                        if ui.add_enabled(index.is_some_and(|index| index > 0), egui::Button::new("Monter")).on_hover_text("Monter le favori").clicked()
                            && let Some(index) = index
                        {
                            self.favorites.swap(index, index - 1);
                            outcome.changed = true;
                        }
                        let index = self.selected_index();
                        if ui.add_enabled(index.is_some_and(|index| index + 1 < self.favorites.len()), egui::Button::new("Descendre")).on_hover_text("Descendre le favori").clicked()
                            && let Some(index) = index
                        {
                            self.favorites.swap(index, index + 1);
                            outcome.changed = true;
                        }
                        if ui.add_enabled(self.selected_id.is_some(), egui::Button::new("Ouvrir")).clicked()
                            && let Some(favorite) = self.selected_favorite()
                        {
                            outcome.open_url = Some(favorite.url.clone());
                        }
                        if ui.add_enabled(self.selected_id.is_some(), egui::Button::new("Supprimer")).clicked() {
                            self.pending_delete = self.selected_id.clone();
                        }
                    });
                    if let Some(id) = self.pending_delete.clone() {
                        let title = self.favorites.iter().find(|favorite| favorite.id == id).map(|favorite| favorite.title.clone()).unwrap_or_else(|| "ce favori".to_owned());
                        columns[0].horizontal_wrapped(|ui| {
                            ui.label(format!("Supprimer « {title} » ?"));
                            if ui.button("Confirmer").clicked() {
                                self.favorites.retain(|favorite| favorite.id != id);
                                self.pending_delete = None;
                                if self.selected_id.as_deref() == Some(&id) {
                                    self.selected_id = self.favorites.first().map(|favorite| favorite.id.clone());
                                }
                                self.editing_id = None;
                                self.draft_title.clear();
                                self.draft_url.clear();
                                outcome.changed = true;
                            }
                            if ui.button("Annuler").clicked() {
                                self.pending_delete = None;
                            }
                        });
                    }
                    columns[1].heading(if self.editing_id.is_some() { "Modifier le favori" } else { "Nouveau favori" });
                    columns[1].add(egui::TextEdit::singleline(&mut self.draft_title).hint_text("Nom affiché"));
                    columns[1].add(egui::TextEdit::singleline(&mut self.draft_url).hint_text("https://exemple.com").desired_width(f32::INFINITY));
                    columns[1].small("Les sites HTTP et HTTPS sont acceptés. Les autres schémas sont bloqués.");
                    if columns[1].button("Enregistrer le favori").clicked() {
                        match self.save_draft() {
                            Ok(()) => outcome.changed = true,
                            Err(error) => outcome.message = Some(error),
                        }
                    }
                    columns[1].add_space(10.0);
                    columns[1].small(format!("{} / {MAX_FAVORITES} favoris", self.favorites.len()));
                });
            });
        self.manager_open = manager_open;
        outcome
    }

    fn add_current(&mut self, raw_url: &str) -> Result<Option<String>, String> {
        let url = normalize_navigation_url(raw_url)?;
        if self
            .favorites
            .iter()
            .any(|favorite| favorite.url == url.as_str())
        {
            return Ok(Some(
                "Cette adresse figure déjà dans les favoris.".to_owned(),
            ));
        }
        if self.favorites.len() >= MAX_FAVORITES {
            return Err(format!(
                "La limite de {MAX_FAVORITES} favoris est atteinte."
            ));
        }
        let host = url.host_str().unwrap_or("Site");
        let title = host.strip_prefix("www.").unwrap_or(host).to_owned();
        let favorite = FavoriteSite {
            id: uuid::Uuid::new_v4().simple().to_string(),
            title,
            url: url.to_string(),
        };
        self.selected_id = Some(favorite.id.clone());
        self.editing_id = Some(favorite.id.clone());
        self.draft_title = favorite.title.clone();
        self.draft_url = favorite.url.clone();
        self.favorites.push(favorite);
        Ok(None)
    }

    fn save_draft(&mut self) -> Result<(), String> {
        let title = self.draft_title.trim();
        if title.is_empty() || title.chars().count() > 80 || title.chars().any(char::is_control) {
            return Err(
                "Le nom du favori doit contenir de 1 à 80 caractères sans contrôle.".to_owned(),
            );
        }
        let url = normalize_navigation_url(&self.draft_url)?.to_string();
        if self.favorites.iter().any(|favorite| {
            Some(favorite.id.as_str()) != self.editing_id.as_deref() && favorite.url == url
        }) {
            return Err("Cette adresse figure déjà dans les favoris.".to_owned());
        }
        if let Some(id) = self.editing_id.as_deref() {
            let favorite = self
                .favorites
                .iter_mut()
                .find(|favorite| favorite.id == id)
                .ok_or_else(|| "Le favori à modifier n’existe plus.".to_owned())?;
            favorite.title = title.to_owned();
            favorite.url = url;
        } else {
            if self.favorites.len() >= MAX_FAVORITES {
                return Err(format!(
                    "La limite de {MAX_FAVORITES} favoris est atteinte."
                ));
            }
            let favorite = FavoriteSite {
                id: uuid::Uuid::new_v4().simple().to_string(),
                title: title.to_owned(),
                url,
            };
            self.selected_id = Some(favorite.id.clone());
            self.editing_id = Some(favorite.id.clone());
            self.favorites.push(favorite);
        }
        Ok(())
    }

    fn selected_index(&self) -> Option<usize> {
        self.favorites
            .iter()
            .position(|favorite| Some(favorite.id.as_str()) == self.selected_id.as_deref())
    }

    fn selected_favorite(&self) -> Option<&FavoriteSite> {
        self.selected_id
            .as_deref()
            .and_then(|id| self.favorites.iter().find(|favorite| favorite.id == id))
    }
}

pub fn normalize_navigation_url(raw: &str) -> Result<url::Url, String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.chars().any(char::is_control) {
        return Err("Saisis une adresse web HTTP ou HTTPS valide.".to_owned());
    }
    if raw.len() > 4096 {
        return Err("L’adresse web ne peut pas dépasser 4 096 octets.".to_owned());
    }
    let candidate = match url::Url::parse(raw) {
        Ok(parsed) if matches!(parsed.scheme(), "https" | "http") => raw.to_owned(),
        Ok(parsed) => {
            let host_port_shorthand = raw
                .split_once(':')
                .is_some_and(|(_, port)| port.starts_with(|c: char| c.is_ascii_digit()));
            if host_port_shorthand && parsed.host_str().is_none() {
                format!("https://{raw}")
            } else {
                return Err(
                    "Seules les adresses web HTTP et HTTPS sans identifiants intégrés sont acceptées."
                        .to_owned(),
                );
            }
        }
        Err(_) => format!("https://{raw}"),
    };
    let parsed = url::Url::parse(&candidate).map_err(|_| "Adresse web invalide.".to_owned())?;
    if !matches!(parsed.scheme(), "https" | "http")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(
            "Seules les adresses web HTTP et HTTPS sans identifiants intégrés sont acceptées."
                .to_owned(),
        );
    }
    Ok(parsed)
}

fn default_favorites() -> Vec<FavoriteSite> {
    PROVIDERS
        .iter()
        .map(|provider| FavoriteSite {
            id: provider.id.to_owned(),
            title: provider.title.to_owned(),
            url: provider.url.to_owned(),
        })
        .collect()
}

fn validate_favorites(favorites: &[FavoriteSite]) -> Result<(), String> {
    if favorites.len() > MAX_FAVORITES {
        return Err(format!(
            "Le registre dépasse la limite de {MAX_FAVORITES} favoris."
        ));
    }
    let mut ids = std::collections::HashSet::new();
    let mut urls = std::collections::HashSet::new();
    for favorite in favorites {
        if favorite.id.trim().is_empty() || !ids.insert(favorite.id.as_str()) {
            return Err(
                "Le registre contient un identifiant de favori vide ou dupliqué.".to_owned(),
            );
        }
        if favorite.title.trim().is_empty()
            || favorite.title.chars().count() > 80
            || favorite.title.chars().any(char::is_control)
        {
            return Err("Le registre contient un nom de favori invalide.".to_owned());
        }
        let url = normalize_navigation_url(&favorite.url)?.to_string();
        if url != favorite.url || !urls.insert(url) {
            return Err("Le registre contient une adresse non canonique ou dupliquée.".to_owned());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_favorites_keep_the_five_sites_as_shortcuts() {
        let favorites = default_favorites();
        let ids: Vec<_> = favorites
            .iter()
            .map(|favorite| favorite.id.as_str())
            .collect();

        assert_eq!(
            ids,
            vec!["meta-ai", "google-flow", "google-vids", "pexels", "pixabay"]
        );
        validate_favorites(&favorites).unwrap();
    }

    #[test]
    fn navigation_accepts_arbitrary_http_and_https_hosts() {
        for address in [
            "https://example.org/path",
            "http://intranet.example:8080/app",
            "localhost:3000",
            "intranet:8080",
        ] {
            assert!(normalize_navigation_url(address).is_ok(), "{address}");
        }
    }

    #[test]
    fn navigation_rejects_unsafe_schemes_and_embedded_credentials() {
        for address in [
            "javascript:alert(1)",
            "file:///C:/private.txt",
            "data:text/html,example",
            "https://user:secret@example.org/",
        ] {
            assert!(normalize_navigation_url(address).is_err(), "{address}");
        }
    }

    #[test]
    fn failed_favorite_load_stays_visible_until_an_explicit_retry() {
        let error = "injected database read failure";
        let mut manager = FavoritesManager {
            load_attempted: true,
            load_error: Some(error.to_owned()),
            ..FavoritesManager::default()
        };

        assert_eq!(manager.ensure_loaded().unwrap_err(), error);
        assert_eq!(manager.ensure_loaded().unwrap_err(), error);
        assert!(!manager.loaded);
    }

    #[test]
    fn duplicate_favorite_ids_and_urls_are_rejected() {
        let favorites = vec![
            FavoriteSite {
                id: "same-id".to_owned(),
                title: "One".to_owned(),
                url: "https://example.org/".to_owned(),
            },
            FavoriteSite {
                id: "same-id".to_owned(),
                title: "Two".to_owned(),
                url: "https://example.net/".to_owned(),
            },
        ];

        assert!(validate_favorites(&favorites).is_err());
        let duplicate_url = vec![
            FavoriteSite {
                id: "first".to_owned(),
                title: "One".to_owned(),
                url: "https://example.org/".to_owned(),
            },
            FavoriteSite {
                id: "second".to_owned(),
                title: "Two".to_owned(),
                url: "https://example.org/".to_owned(),
            },
        ];
        assert!(validate_favorites(&duplicate_url).is_err());
    }
}
