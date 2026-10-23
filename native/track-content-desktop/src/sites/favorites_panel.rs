use super::bookmarks::{self, SyncSnapshot};
use eframe::egui::{self, Align, Layout, RichText, Ui};
use serde_json::Value;

const MAX_VISIBLE_FAVORITES: usize = 100;

#[derive(Clone, Debug)]
struct FavoriteSite {
    title: String,
    url: String,
    location: String,
}

#[derive(Default)]
pub(super) struct AddFormState {
    open: bool,
    title: String,
    url: String,
    submitting: bool,
    error: Option<String>,
    message: Option<String>,
    awaiting_sync_url: Option<String>,
}

impl AddFormState {
    pub fn begin_add(&mut self) {
        self.open = true;
        self.error = None;
        self.message = None;
    }

    pub fn begin_submission(&mut self) {
        self.submitting = true;
        self.error = None;
        self.message = Some("Enregistrement dans Chromium…".to_owned());
    }

    pub fn begin_folder_ensure(&mut self) {
        self.error = None;
        self.message = Some("Préparation du dossier dans Chromium…".to_owned());
    }

    pub fn validation_error(&mut self, error: String) {
        self.open = true;
        self.submitting = false;
        self.error = Some(error);
        self.message = None;
    }

    pub fn finish_submission(&mut self, url: &str, error: Option<String>) {
        self.submitting = false;
        if let Some(error) = error {
            self.open = true;
            self.error = Some(format!("Impossible d’ajouter le favori : {error}"));
            self.message = None;
            self.awaiting_sync_url = None;
            return;
        }

        self.open = false;
        self.title.clear();
        self.url.clear();
        self.error = None;
        self.message = Some(
            "Favori enregistré dans Chromium · synchronisation de la liste en cours.".to_owned(),
        );
        self.awaiting_sync_url = Some(url.to_owned());
    }

    pub fn folder_ensure_result(&mut self, error: Option<String>) {
        match error {
            Some(error) => {
                self.error = Some(format!(
                    "Le dossier site content n’a pas pu être préparé : {error}"
                ));
                self.message = None;
            }
            None => {
                self.error = None;
                self.message = Some("Dossier prêt : Autres favoris → site content.".to_owned());
            }
        }
    }

    fn observe_sync(&mut self, favorites: &[FavoriteSite]) {
        let Some(url) = self.awaiting_sync_url.as_deref() else {
            return;
        };
        if favorites.iter().any(|favorite| favorite.url == url) {
            self.awaiting_sync_url = None;
            self.message =
                Some("Favori synchronisé dans Autres favoris → site content.".to_owned());
        }
    }
}

pub(super) enum Action {
    Open(String),
    Manage,
    Retry,
    Submit { title: String, url: String },
}

pub(super) fn show(
    ui: &mut Ui,
    snapshot: &SyncSnapshot,
    form_state: &mut AddFormState,
) -> Option<Action> {
    let tree = snapshot.tree.as_ref();
    let folder = tree.and_then(site_content_folder);
    let favorites = folder.map(collect_favorites).unwrap_or_default();
    form_state.observe_sync(&favorites);
    let legacy_count = tree
        .map(bookmarks::legacy_site_content_count)
        .unwrap_or_default();
    let mut action = None;

    if ui.available_width() < 520.0 {
        ui.heading("Sites favoris");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Ajouter une URL").clicked() {
                form_state.begin_add();
            }
            if ui.button("Gérer les favoris").clicked() {
                action = Some(Action::Manage);
            }
            if snapshot.retry_available && ui.small_button("Réessayer").clicked() {
                action = Some(Action::Retry);
            }
        });
    } else {
        ui.horizontal(|ui| {
            ui.heading("Sites favoris");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Gérer les favoris").clicked() {
                    action = Some(Action::Manage);
                }
                if ui.button("Ajouter une URL").clicked() {
                    form_state.begin_add();
                }
                if snapshot.retry_available && ui.small_button("Réessayer").clicked() {
                    action = Some(Action::Retry);
                }
            });
        });
    }

    ui.small(status_label(
        snapshot,
        folder.is_some(),
        favorites.len(),
        legacy_count,
    ));

    if form_state.open {
        ui.add_space(8.0);
        show_add_form(ui, form_state, &mut action);
    }

    if folder.is_some() {
        if !favorites.is_empty() {
            let columns_count = if ui.available_width() >= 680.0 {
                3
            } else if ui.available_width() >= 430.0 {
                2
            } else {
                1
            };
            let mut columns = (0..columns_count).map(|_| Vec::new()).collect::<Vec<_>>();
            for (index, favorite) in favorites.iter().enumerate() {
                columns[index % columns_count].push(favorite);
            }

            ui.add_space(8.0);
            let style = ui.style().clone();
            ui.columns(columns_count, |column_uis| {
                for (column_index, items) in columns.iter().enumerate() {
                    for favorite in items {
                        egui::Frame::group(&style).show(&mut column_uis[column_index], |card| {
                            card.horizontal(|card| {
                                card.vertical(|details| {
                                    details.label(RichText::new(&favorite.title).strong());
                                    details.small(&favorite.location);
                                });
                                card.with_layout(Layout::right_to_left(Align::Center), |actions| {
                                    if actions.button("Ouvrir").clicked() {
                                        action = Some(Action::Open(favorite.url.clone()));
                                    }
                                });
                            });
                        });
                        column_uis[column_index].add_space(6.0);
                    }
                }
            });
        } else {
            ui.add_space(8.0);
            ui.label("Aucune URL HTTP ou HTTPS dans le dossier « site content ».");
        }
        if legacy_count > 0 {
            ui.small(format!(
                "Les {legacy_count} URL de « Track Content » seront reprises à l’ouverture du gestionnaire ou au premier ajout."
            ));
        }
    } else if snapshot.tree.is_some() {
        ui.add_space(8.0);
        ui.label("Le dossier « site content » sera créé dans « Autres favoris » à l’ouverture du gestionnaire ou au premier ajout.");
        if legacy_count > 0 {
            ui.small(format!(
                "Les {legacy_count} URL de « Track Content » seront conservées lors de la reprise."
            ));
        }
    } else if let Some(error) = snapshot.last_error.as_deref() {
        ui.add_space(4.0);
        ui.small(error);
    }

    if let Some(message) = form_state.message.as_deref() {
        ui.add_space(4.0);
        ui.small(message);
    }
    if let Some(error) = form_state.error.as_deref() {
        ui.add_space(4.0);
        ui.colored_label(crate::ui_theme::warning(ui), error);
    }

    ui.add_space(4.0);
    ui.small("Les autres modifications se font dans le gestionnaire Chromium.");
    action
}

fn status_label(
    snapshot: &SyncSnapshot,
    folder_exists: bool,
    favorite_count: usize,
    legacy_count: usize,
) -> String {
    match (snapshot.state, folder_exists) {
        ("synchronized", true) if legacy_count > 0 => format!(
            "{favorite_count} sites · {legacy_count} URL historiques à reprendre · Autres favoris → site content"
        ),
        ("synchronized", true) if favorite_count == 1 => {
            "1 site · Autres favoris → site content".to_owned()
        }
        ("synchronized", true) => {
            format!("{favorite_count} sites · Autres favoris → site content")
        }
        ("stale", true) => {
            format!(
                "{favorite_count} sites · dernière lecture valide · Autres favoris → site content"
            )
        }
        ("reading", _) => "Lecture des favoris du Navigateur…".to_owned(),
        ("synchronized", false) if legacy_count > 0 => format!(
            "Dossier à préparer · {legacy_count} favoris à reprendre depuis « Track Content »"
        ),
        ("synchronized", false) => {
            "Dossier absent · création au premier ajout ou à l’ouverture du gestionnaire".to_owned()
        }
        ("stale", false) if legacy_count > 0 => {
            format!("Lecture en retard · {legacy_count} favoris historiques à reprendre")
        }
        ("stale", false) => {
            "Lecture des favoris en retard · dernier arbre valide conservé".to_owned()
        }
        _ => "Favoris du Navigateur indisponibles".to_owned(),
    }
}

fn show_add_form(ui: &mut Ui, state: &mut AddFormState, action: &mut Option<Action>) {
    egui::Frame::group(ui.style()).show(ui, |form| {
        form.label("Ajouter dans Autres favoris → site content");
        let available_width = form.available_width();
        if available_width >= 620.0 {
            form.horizontal(|form| {
                form.vertical(|field| {
                    field.small("Nom du site (facultatif)");
                    field.add_enabled(
                        !state.submitting,
                        egui::TextEdit::singleline(&mut state.title)
                            .desired_width((available_width * 0.31).clamp(150.0, 250.0)),
                    );
                });
                form.vertical(|field| {
                    field.small("URL");
                    field.add_enabled(
                        !state.submitting,
                        egui::TextEdit::singleline(&mut state.url)
                            .desired_width((available_width * 0.42).clamp(220.0, 360.0)),
                    );
                });
                form.vertical(|buttons| {
                    buttons.add_space(14.0);
                    if buttons
                        .add_enabled(!state.submitting, egui::Button::new("Enregistrer"))
                        .clicked()
                    {
                        *action = Some(Action::Submit {
                            title: state.title.clone(),
                            url: state.url.clone(),
                        });
                    }
                    if buttons
                        .add_enabled(!state.submitting, egui::Button::new("Annuler"))
                        .clicked()
                    {
                        state.open = false;
                    }
                });
            });
        } else {
            form.small("Nom du site (facultatif)");
            form.add_enabled(
                !state.submitting,
                egui::TextEdit::singleline(&mut state.title).desired_width(available_width),
            );
            form.small("URL");
            form.add_enabled(
                !state.submitting,
                egui::TextEdit::singleline(&mut state.url).desired_width(available_width),
            );
            form.horizontal(|buttons| {
                if buttons
                    .add_enabled(!state.submitting, egui::Button::new("Enregistrer"))
                    .clicked()
                {
                    *action = Some(Action::Submit {
                        title: state.title.clone(),
                        url: state.url.clone(),
                    });
                }
                if buttons
                    .add_enabled(!state.submitting, egui::Button::new("Annuler"))
                    .clicked()
                {
                    state.open = false;
                }
            });
        }

        if state.submitting {
            form.small("Enregistrement dans le Navigateur…");
        }
    });
}

fn site_content_folder(tree: &Value) -> Option<&Value> {
    tree.get("roots")
        .and_then(|roots| roots.get("other"))
        .and_then(|root| root.get("children"))
        .and_then(Value::as_array)?
        .iter()
        .find(|node| {
            node.get("type").and_then(Value::as_str) == Some("folder")
                && node
                    .get("name")
                    .and_then(Value::as_str)
                    .is_some_and(|name| {
                        name.eq_ignore_ascii_case(bookmarks::SITE_CONTENT_FOLDER_TITLE)
                    })
        })
}

fn collect_favorites(folder: &Value) -> Vec<FavoriteSite> {
    fn visit(node: &Value, favorites: &mut Vec<FavoriteSite>) {
        if favorites.len() >= MAX_VISIBLE_FAVORITES {
            return;
        }
        match node.get("type").and_then(Value::as_str) {
            Some("url") => {
                let Some(url) = node.get("url").and_then(Value::as_str) else {
                    return;
                };
                let Ok(parsed) = bookmarks::normalize_navigation_url(url) else {
                    return;
                };
                let Some(host) = parsed.host_str() else {
                    return;
                };
                let path = parsed.path();
                let location = if path == "/" {
                    host.to_owned()
                } else {
                    format!("{host}{path}")
                };
                let title = node
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| host.to_owned());
                favorites.push(FavoriteSite {
                    title,
                    url: parsed.to_string(),
                    location,
                });
            }
            Some("folder") | None => {
                if let Some(children) = node.get("children").and_then(Value::as_array) {
                    for child in children {
                        visit(child, favorites);
                    }
                }
            }
            _ => {}
        }
    }

    let mut favorites = Vec::new();
    if let Some(children) = folder.get("children").and_then(Value::as_array) {
        for child in children {
            visit(child, &mut favorites);
        }
    }
    favorites
}
