use super::{editing_studio_theme::*, egui};
use crate::{
    editing_studio::CompositionAssetKind,
    editing_studio::Workspace as StudioWorkspace,
    quiz_video::{self, Template},
};

#[derive(Clone, Debug)]
pub(super) struct QuizTemplateDragPayload {
    pub template_id: String,
    pub animation_variant: String,
    pub duration_us: i64,
    pub background_color: String,
    pub accent_color: String,
    pub secondary_color: String,
}

const TEMPLATE_ORDER: [&str; 3] = [
    "africa-flags-scanner",
    "africa-flags-mosaic",
    "africa-flags-scoreboard",
];

pub(super) fn templates_panel(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &StudioWorkspace) {
    ui.label(
        egui::RichText::new("GABARITS QUIZ")
            .small()
            .strong()
            .color(ACCENT),
    );
    ui.label(
        egui::RichText::new("Glisse un gabarit sur une piste pour créer un quiz modifiable.")
            .small()
            .color(TEXT_MUTED),
    );
    ui.add_space(8.0);

    let quiz_layout_supported = workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| {
            crate::editing_studio::CompositionAspectRatio::supports_quiz_layout(
                composition.width,
                composition.height,
            )
        });
    let can_drag = quiz_layout_supported && !workspace.composition.read_only();
    if workspace.composition.active.is_some() && !quiz_layout_supported {
        ui.label(
            egui::RichText::new(
                "Choisis le format 9:16 vertical ou 16:9 paysage pour déposer un gabarit Quiz.",
            )
            .small()
            .color(TEXT_MUTED),
        );
    }
    let mut templates = TEMPLATE_ORDER
        .iter()
        .filter_map(|id| {
            quiz_video::TEMPLATES
                .iter()
                .find(|template| template.id == *id)
        })
        .collect::<Vec<_>>();
    if templates.len() != quiz_video::TEMPLATES.len() {
        templates = quiz_video::TEMPLATES.iter().collect();
    }

    egui::ScrollArea::vertical()
        .id_salt("studio-quiz-template-catalog")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for template in templates {
                template_card(ui, ctx, template, can_drag);
                ui.add_space(6.0);
            }
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(format!(
                    "Chaque dépôt crée un clip Quiz autonome · {} s · {}–{} s",
                    quiz_video::DEFAULT_DURATION_SECONDS,
                    quiz_video::MIN_DURATION_SECONDS,
                    quiz_video::MAX_DURATION_SECONDS
                ))
                .small()
                .color(TEXT_MUTED),
            );
        });
}

fn template_card(ui: &mut egui::Ui, ctx: &egui::Context, template: &Template, can_drag: bool) {
    let card_id = egui::Id::new(("studio-quiz-template-card", template.id));
    ui.interact(
        egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO),
        card_id,
        egui::Sense::click_and_drag(),
    );
    let frame = egui::Frame::new()
        .fill(PANEL_RAISED)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                template_glyph(ui, template);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(template.name)
                            .small()
                            .strong()
                            .color(TEXT),
                    );
                    ui.label(
                        egui::RichText::new(template.description)
                            .small()
                            .color(TEXT_MUTED),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "{} s  ·  GLISSER DANS LA TIMELINE",
                            quiz_video::DEFAULT_DURATION_SECONDS
                        ))
                        .small()
                        .strong()
                        .color(
                            parse_color(template.accent_color)
                                .map(|rgb| egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
                                .unwrap_or(ACCENT),
                        ),
                    );
                });
                let accent = parse_color(template.accent_color)
                    .map(|rgb| egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
                    .unwrap_or(ACCENT);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (badge_rect, _) =
                        ui.allocate_exact_size(egui::vec2(68.0, 22.0), egui::Sense::hover());
                    let painter = ui.painter();
                    painter.rect_filled(
                        badge_rect,
                        egui::CornerRadius::same(9),
                        accent.gamma_multiply(0.16),
                    );
                    painter.text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "9:16 / 16:9",
                        egui::FontId::proportional(8.0),
                        accent,
                    );
                });
            });
        });
    let response = ui.interact(frame.response.rect, card_id, egui::Sense::click_and_drag());
    if response.drag_started() && can_drag {
        egui::DragAndDrop::set_payload(
            ctx,
            QuizTemplateDragPayload {
                template_id: template.id.to_owned(),
                animation_variant: template.animation_variant.to_owned(),
                duration_us: i64::from(quiz_video::DEFAULT_DURATION_SECONDS) * 1_000_000,
                background_color: template.background_color.to_owned(),
                accent_color: template.accent_color.to_owned(),
                secondary_color: template.secondary_color.to_owned(),
            },
        );
    }
    response
        .on_hover_cursor(if can_drag {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::NotAllowed
        })
        .on_hover_text(if can_drag {
            "Glisser ce gabarit sur une piste de la timeline"
        } else {
            "Ouvre un montage modifiable pour déposer un gabarit"
        });
}

fn template_glyph(ui: &mut egui::Ui, template: &Template) {
    let size = egui::vec2(46.0, 46.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    let background = parse_color(template.background_color)
        .map(|rgb| egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
        .unwrap_or(PANEL);
    let accent = parse_color(template.accent_color)
        .map(|rgb| egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
        .unwrap_or(ACCENT);
    let secondary = parse_color(template.secondary_color)
        .map(|rgb| egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
        .unwrap_or(ACCENT);
    painter.rect_filled(rect, egui::CornerRadius::same(5), background);
    match template.animation_variant {
        "scanner-reveal" => {
            let card = rect.shrink(7.0);
            painter.rect_filled(card, egui::CornerRadius::same(4), PANEL_HEADER);
            painter.rect_stroke(
                card,
                egui::CornerRadius::same(4),
                egui::Stroke::new(1.0, accent),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    egui::pos2(card.left() + 2.0, card.center().y),
                    egui::pos2(card.right() - 2.0, card.center().y),
                ],
                egui::Stroke::new(2.0, accent),
            );
        }
        "mosaic-pop" => {
            let tile = egui::vec2(15.0, 15.0);
            for (index, color) in [
                accent,
                secondary,
                egui::Color32::from_rgb(60, 170, 109),
                egui::Color32::from_rgb(247, 247, 239),
            ]
            .into_iter()
            .enumerate()
            {
                let col = index % 2;
                let row = index / 2;
                let min =
                    rect.left_top() + egui::vec2(8.0 + col as f32 * 17.0, 8.0 + row as f32 * 17.0);
                painter.rect_filled(
                    egui::Rect::from_min_size(min, tile),
                    egui::CornerRadius::same(3),
                    color,
                );
            }
        }
        _ => {
            painter.rect_filled(rect.shrink(7.0), egui::CornerRadius::same(7), PANEL_HEADER);
            painter.rect_stroke(
                rect.shrink(7.0),
                egui::CornerRadius::same(7),
                egui::Stroke::new(1.2, accent),
                egui::StrokeKind::Inside,
            );
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "03",
                egui::FontId::proportional(12.0),
                accent,
            );
        }
    }
}

pub(super) fn quiz_clip_inspector(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(mut clip) = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .quiz_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .cloned()
        })
    else {
        return;
    };
    let image_assets = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            composition
                .assets
                .iter()
                .filter(|asset| asset.kind == CompositionAssetKind::Image)
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let editable = !workspace.composition.read_only()
        && !workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|composition| composition.track_is_locked(&clip.track_id));
    let mut changed = false;
    let mut unpack = false;

    ui.label(
        egui::RichText::new(format!(
            "QUIZ CLIP · {}",
            clip.draft.country().name.to_uppercase()
        ))
        .small()
        .strong()
        .color(ACCENT),
    );
    ui.add_space(8.0);
    if !editable {
        ui.label(
            egui::RichText::new("La piste est verrouillée ou le montage est en lecture seule.")
                .small()
                .color(TEXT_MUTED),
        );
        ui.add_space(6.0);
    }

    ui.add_enabled_ui(editable, |ui| {
        let template = quiz_video::get_template(&clip.draft.template_id);
        let mut selected_template = template.id.to_owned();
        ui.horizontal(|ui| {
            ui.label("Gabarit");
            egui::ComboBox::from_id_salt(("quiz-template", clip.clip_id.as_str()))
                .selected_text(template.name)
                .show_ui(ui, |ui| {
                    for option in quiz_video::TEMPLATES {
                        ui.selectable_value(&mut selected_template, option.id.to_owned(), option.name);
                    }
                });
            ui.label("Durée");
            changed |= ui
                .add(
                    egui::Slider::new(
                        &mut clip.draft.duration_seconds,
                        quiz_video::MIN_DURATION_SECONDS..=quiz_video::MAX_DURATION_SECONDS,
                    )
                    .suffix(" s"),
                )
                .changed();
        });
        if selected_template != clip.draft.template_id {
            let previous = quiz_video::get_template(&clip.draft.template_id);
            let new_template = quiz_video::get_template(&selected_template);
            if clip.background_color == previous.background_color {
                clip.background_color = new_template.background_color.to_owned();
            }
            if clip.accent_color == previous.accent_color {
                clip.accent_color = new_template.accent_color.to_owned();
            }
            if clip.secondary_color == previous.secondary_color {
                clip.secondary_color = new_template.secondary_color.to_owned();
            }
            clip.draft.set_template(&selected_template);
            changed = true;
        }

        ui.add_space(4.0);
        ui.label("Pays rapide");
        let is_preset = !clip.customized;
        ui.horizontal_wrapped(|ui| {
            for (country_id, label) in [("ghana", "Ghana"), ("senegal", "Sénégal"), ("nigeria", "Nigeria")] {
                if ui.selectable_label(is_preset && clip.draft.country_id == country_id, label).clicked() {
                    let duration_seconds = clip.draft.duration_seconds;
                    clip.draft.set_country(country_id);
                    clip.draft.duration_seconds = duration_seconds;
                    clip.customized = false;
                    changed = true;
                }
            }
            if ui.selectable_label(clip.customized, "Personnalisé").clicked() {
                clip.customized = true;
                changed = true;
            }
        });

        ui.add_space(4.0);
        ui.label("Question");
        let question_width = ui.available_width();
        let question_changed = ui
            .add(
                egui::TextEdit::multiline(&mut clip.draft.question)
                    .desired_rows(2)
                    .desired_width(question_width)
                    .char_limit(2_000)
                    .hint_text("Saisis la question…"),
            )
            .changed();
        changed |= question_changed;
        clip.customized |= question_changed;

        if clip.draft.options.len() != 3 {
            clip.draft.options.resize(3, String::new());
            clip.draft.options.truncate(3);
            clip.draft.correct_index = clip.draft.correct_index.min(2);
            changed = true;
        }
        ui.add_space(5.0);
        ui.label("Options · choisir la bonne réponse");
        for index in 0..3 {
            let letter = char::from(b'A' + index as u8);
            ui.horizontal(|ui| {
                let correct_changed = ui.radio_value(&mut clip.draft.correct_index, index, "").changed();
                changed |= correct_changed;
                clip.customized |= correct_changed;
                ui.label(egui::RichText::new(letter.to_string()).small().color(TEXT_MUTED));
                let option_width = ui.available_width();
                let option_changed = ui
                    .add(
                        egui::TextEdit::singleline(&mut clip.draft.options[index])
                            .desired_width(option_width)
                            .char_limit(100)
                            .hint_text(format!("Choix {letter}")),
                    )
                    .changed();
                changed |= option_changed;
                clip.customized |= option_changed;
            });
        }

        ui.add_space(5.0);
        ui.label("Explication");
        let explanation_width = ui.available_width();
        let explanation_changed = ui
            .add(
                egui::TextEdit::multiline(&mut clip.draft.explanation)
                    .desired_rows(2)
                    .desired_width(explanation_width)
                    .char_limit(2_000)
                    .hint_text("Ajoute le fait à retenir…"),
            )
            .changed();
        changed |= explanation_changed;
        clip.customized |= explanation_changed;

        ui.add_space(5.0);
        ui.label("Indice visuel");
        let selected_image_name = clip
            .clue_asset_id
            .as_deref()
            .and_then(|asset_id| image_assets.iter().find(|asset| asset.asset_id == asset_id))
            .map_or_else(|| format!("Drapeau CSS · {}", clip.draft.country().name), |asset| asset.name.clone());
        let mut selected_asset = clip.clue_asset_id.clone();
        egui::ComboBox::from_id_salt(("quiz-clue-asset", clip.clip_id.as_str()))
            .selected_text(selected_image_name)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut selected_asset, None, "Drapeau CSS généré");
                for asset in &image_assets {
                    ui.selectable_value(&mut selected_asset, Some(asset.asset_id.clone()), &asset.name);
                }
            });
        if selected_asset != clip.clue_asset_id {
            clip.clue_asset_id = selected_asset;
            changed = true;
        }
        if clip.clue_asset_id.is_some() {
            ui.label(egui::RichText::new("L’image remplace le drapeau CSS; le motif du pays n’est plus synchronisé automatiquement.").small().color(egui::Color32::from_rgb(207, 174, 105)));
        } else {
            ui.label(egui::RichText::new("Le drapeau généré suit le pays sélectionné.").small().color(TEXT_MUTED));
        }

        ui.add_space(5.0);
        ui.label("Couleurs");
        ui.horizontal_wrapped(|ui| {
            changed |= color_field(ui, "Fond", &mut clip.background_color);
            changed |= color_field(ui, "Accent", &mut clip.accent_color);
            changed |= color_field(ui, "Secondaire", &mut clip.secondary_color);
        });

        ui.add_space(5.0);
        ui.label("CTA");
        let cta_width = ui.available_width();
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut clip.cta_text)
                    .desired_width(cta_width)
                    .char_limit(300)
                    .hint_text("Appel à l’action de fin…"),
            )
            .changed();

        ui.add_space(8.0);
        unpack = ui
            .button("⚡ Éclater en calques sur la timeline")
            .on_hover_text("Remplace le clip Quiz par des calques natifs modifiables, liés dans un groupe.")
            .clicked();
    });

    if changed {
        clip.draft.touch();
        workspace
            .composition
            .update_quiz_clip(clip, &format!("quiz-inspector:{clip_id}"));
    }
    if unpack {
        workspace.composition.unpack_quiz_clip_to_layers(&clip_id);
    }
}

fn color_field(ui: &mut egui::Ui, label: &str, color_hex: &mut String) -> bool {
    ui.label(label);
    let color = quiz_video::get_template("africa-flags-mosaic");
    let fallback = parse_color(color.background_color).unwrap_or([18, 24, 45]);
    let rgb = parse_color(color_hex).unwrap_or(fallback);
    let mut color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    if ui.color_edit_button_srgba(&mut color).changed() {
        *color_hex = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
        true
    } else {
        false
    }
}

fn parse_color(hex: &str) -> Option<[u8; 3]> {
    crate::editing_studio::parse_color(hex)
}
