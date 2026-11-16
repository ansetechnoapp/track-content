use super::{editing_studio_theme::*, egui};
use crate::{
    editing_studio::CompositionAssetKind,
    editing_studio::Workspace as StudioWorkspace,
    editing_studio::TemplateManifest,
    quiz_video,
};
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub(super) struct QuizTemplateDragPayload {
    pub template_id: String,
    pub duration_seconds: u32,
}

fn bundled_manifests() -> &'static Result<Vec<TemplateManifest>, String> {
    static MANIFESTS: OnceLock<Result<Vec<TemplateManifest>, String>> = OnceLock::new();
    MANIFESTS.get_or_init(crate::editing_studio::bundled_manifests)
}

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
    let templates = match bundled_manifests() {
        Ok(manifests) => manifests
            .iter()
            .filter(|manifest| manifest.category == "quiz")
            .collect::<Vec<_>>(),
        Err(error) => {
            ui.colored_label(egui::Color32::LIGHT_RED, format!("Manifestes Quiz indisponibles : {error}"));
            return;
        }
    };
    if templates.is_empty() {
        ui.label(egui::RichText::new("Aucun gabarit Quiz n’est intégré.").small().color(TEXT_MUTED));
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("studio-quiz-template-catalog")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let available_w = ui.available_width();
            const GAP: f32 = 8.0;
            const TARGET_SIZE: f32 = 74.0;
            let cols = (((available_w + GAP) / (TARGET_SIZE + GAP)).floor() as usize).clamp(2, 5);
            let card_w = ((available_w - (cols - 1) as f32 * GAP) / cols as f32).floor();

            for chunk in templates.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for template in chunk {
                        template_card(ui, ctx, template, card_w, can_drag);
                    }
                });
                ui.add_space(GAP);
            }
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Chaque dépôt crée des calques natifs · durée selon le gabarit")
                .small()
                .color(TEXT_MUTED),
            );
        });
}

fn template_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    template: &TemplateManifest,
    card_w: f32,
    can_drag: bool,
) {
    let card_id = egui::Id::new(("studio-quiz-template-card", template.id.as_str()));
    let label_height = 24.0;
    let card_size = egui::vec2(card_w, card_w + label_height);
    let (rect, _) = ui.allocate_exact_size(card_size, egui::Sense::hover());
    let response = ui.interact(rect, card_id, egui::Sense::click_and_drag());

    if response.drag_started() && can_drag {
        egui::DragAndDrop::set_payload(
            ctx,
            QuizTemplateDragPayload {
                template_id: template.id.clone(),
                duration_seconds: template.duration_seconds_default,
            },
        );
    }

    let is_hovered = response.hovered();
    let is_dragged = response.dragged();
    let thumbnail_rect = egui::Rect::from_min_size(rect.min, egui::vec2(card_w, card_w));
    let painter = ui.painter();

    painter.rect_filled(thumbnail_rect, egui::CornerRadius::same(6), PANEL_RAISED);
    paint_template_thumbnail(painter, thumbnail_rect, template);

    painter.rect_stroke(
        thumbnail_rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(
            if is_hovered || is_dragged { 1.5 } else { 1.0 },
            if is_hovered || is_dragged { ACCENT } else { SEPARATOR },
        ),
        egui::StrokeKind::Inside,
    );

    let badge_rect = egui::Rect::from_min_size(
        thumbnail_rect.left_top() + egui::vec2(4.0, 4.0),
        egui::vec2(28.0, 14.0),
    );
    painter.rect_filled(
        badge_rect,
        egui::CornerRadius::same(3),
        egui::Color32::from_black_alpha(160),
    );
    painter.text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        "9:16",
        egui::FontId::proportional(8.5),
        ACCENT,
    );

    let icon_center = egui::pos2(thumbnail_rect.right() - 12.0, thumbnail_rect.bottom() - 12.0);
    painter.circle_filled(
        icon_center,
        9.0,
        egui::Color32::from_black_alpha(175),
    );
    painter.circle_stroke(
        icon_center,
        9.0,
        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(50)),
    );
    let icon_color = if is_hovered || is_dragged { ACCENT } else { TEXT };
    painter.line_segment(
        [icon_center - egui::vec2(4.0, 0.0), icon_center + egui::vec2(4.0, 0.0)],
        egui::Stroke::new(1.5, icon_color),
    );
    painter.line_segment(
        [icon_center - egui::vec2(0.0, 4.0), icon_center + egui::vec2(0.0, 4.0)],
        egui::Stroke::new(1.5, icon_color),
    );

    let label_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left(), thumbnail_rect.bottom() + 4.0),
        rect.max,
    );
    let galley = painter.layout_no_wrap(
        template.name.clone(),
        egui::FontId::proportional(11.0),
        if is_hovered || is_dragged { ACCENT } else { TEXT },
    );
    let label_pos = egui::pos2(
        (label_rect.center().x - galley.size().x * 0.5).max(label_rect.left()),
        label_rect.top(),
    );
    painter.galley(
        label_pos,
        galley,
        if is_hovered || is_dragged { ACCENT } else { TEXT },
    );

    response
        .on_hover_cursor(if can_drag {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::NotAllowed
        })
        .on_hover_ui(|ui| {
            ui.label(egui::RichText::new(template.name.clone()).strong().color(TEXT));
            ui.label(
                egui::RichText::new(template.description.clone())
                    .size(TEXT_SMALL)
                    .color(TEXT_MUTED),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{} s · Glisser sur une piste de la timeline",
                    template.duration_seconds_default
                ))
                .size(TEXT_TINY)
                .color(ACCENT),
            );
        });
}

fn paint_template_thumbnail(painter: &egui::Painter, rect: egui::Rect, template: &TemplateManifest) {
    let background = manifest_color(template, "backgroundColor", PANEL);
    let accent = manifest_color(template, "accentColor", ACCENT);
    let secondary = manifest_color(template, "secondaryColor", egui::Color32::from_rgb(60, 170, 109));
    painter.rect_filled(rect, egui::CornerRadius::same(6), background);

    match template.id.as_str() {
        "quiz-scanner-dynamic" => {
            let card = rect.shrink(rect.width() * 0.18);
            painter.rect_filled(card, egui::CornerRadius::same(4), PANEL_HEADER);
            painter.rect_stroke(card, egui::CornerRadius::same(4), egui::Stroke::new(1.2, accent), egui::StrokeKind::Inside);
            painter.line_segment(
                [egui::pos2(card.left() + 2.0, card.center().y), egui::pos2(card.right() - 2.0, card.center().y)],
                egui::Stroke::new(2.0, accent),
            );
        }
        "quiz-mosaic" => {
            let gap = 3.0;
            let tile_size = rect.width() * 0.31;
            let total = tile_size * 2.0 + gap;
            let origin = rect.center() - egui::vec2(total * 0.5, total * 0.5);
            for (index, color) in [accent, secondary, egui::Color32::from_rgb(247, 247, 239), PANEL_HEADER].into_iter().enumerate() {
                let col = index % 2;
                let row = index / 2;
                let min = origin + egui::vec2(col as f32 * (tile_size + gap), row as f32 * (tile_size + gap));
                painter.rect_filled(egui::Rect::from_min_size(min, egui::vec2(tile_size, tile_size)), egui::CornerRadius::same(3), color);
            }
        }
        "quiz-scoreboard" => {
            let board = rect.shrink(rect.width() * 0.16);
            painter.rect_filled(board, egui::CornerRadius::same(5), PANEL_HEADER);
            painter.rect_stroke(board, egui::CornerRadius::same(5), egui::Stroke::new(1.1, accent), egui::StrokeKind::Inside);
            painter.text(egui::pos2(board.center().x, board.top() + board.height() * 0.28), egui::Align2::CENTER_CENTER, "03 : 02", egui::FontId::proportional(rect.width() * 0.16), accent);
            for row in 0..3 {
                let y = board.top() + board.height() * (0.53 + row as f32 * 0.15);
                painter.line_segment([egui::pos2(board.left() + 5.0, y), egui::pos2(board.right() - 5.0, y)], egui::Stroke::new(1.0, secondary));
            }
        }
        _ => {
            let inner = rect.shrink(rect.width() * 0.18);
            painter.rect_filled(inner, egui::CornerRadius::same(6), PANEL_HEADER);
            painter.rect_stroke(inner, egui::CornerRadius::same(6), egui::Stroke::new(1.2, accent), egui::StrokeKind::Inside);
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "QUIZ", egui::FontId::proportional(13.0), accent);
        }
    }
}

fn manifest_color(manifest: &TemplateManifest, key: &str, fallback: egui::Color32) -> egui::Color32 {
    manifest.parameters.iter()
        .find(|parameter| parameter.key == key)
        .and_then(|parameter| parameter.default.as_str())
        .and_then(parse_color)
        .map(|rgb| egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
        .unwrap_or(fallback)
}

pub(super) fn quiz_template_inspector(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.as_deref() else {
        return;
    };
    let Some((instance, image_assets, tracks_editable)) = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            let instance = composition.template_instances.iter().find(|instance| {
                instance.category == "quiz"
                    && instance.member_clip_ids.iter().any(|member| member == clip_id)
            })?;
            let tracks_editable = instance.track_ids.values().all(|track_id| {
                !composition.track_is_locked(track_id)
            });
            let image_assets = composition.assets.iter()
                .filter(|asset| asset.kind == CompositionAssetKind::Image)
                .cloned()
                .collect::<Vec<_>>();
            Some((instance.clone(), image_assets, tracks_editable))
        })
    else {
        return;
    };
    let manifest = match bundled_manifests() {
        Ok(manifests) => manifests.iter().find(|manifest| manifest.id == instance.template_id),
        Err(error) => {
            ui.colored_label(egui::Color32::LIGHT_RED, format!("Manifestes Quiz indisponibles : {error}"));
            return;
        }
    };
    let Some(manifest) = manifest else {
        ui.colored_label(egui::Color32::LIGHT_RED, format!("Le manifeste « {} » n’est plus intégré.", instance.template_id));
        return;
    };

    let mut parameters = instance.parameters.iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<Map<String, Value>>();
    let has_parameter = |key: &str| manifest.parameters.iter().any(|parameter| parameter.key == key);
    let mut changed = false;
    let mut detach = false;

    ui.label(egui::RichText::new(format!("GABARIT QUIZ · {}", manifest.name.to_uppercase())).small().strong().color(ACCENT));
    ui.label(egui::RichText::new(format!("{} s · {} calques natifs", instance.duration_us / 1_000_000, instance.member_clip_ids.len())).small().color(TEXT_MUTED));
    ui.add_space(8.0);
    if !tracks_editable || workspace.composition.read_only() {
        ui.label(egui::RichText::new("Une piste est verrouillée ou le montage est en lecture seule.").small().color(TEXT_MUTED));
        ui.add_space(6.0);
    }

    ui.add_enabled_ui(tracks_editable && !workspace.composition.read_only(), |ui| {
        if has_parameter("subject") {
            changed |= template_text_parameter(ui, &instance.instance_id, manifest, &mut parameters, "subject", "Sujet", false);
        }
        if has_parameter("question") {
            changed |= template_text_parameter(ui, &instance.instance_id, manifest, &mut parameters, "question", "Question", true);
        }

        if has_parameter("options") {
            let mut options = parameters.get("options")
                .and_then(Value::as_array)
                .map(|values| values.iter().map(|value| value.as_str().unwrap_or_default().to_owned()).collect::<Vec<_>>())
                .unwrap_or_default();
            if options.len() < 2 || options.len() > 4 {
                ui.colored_label(egui::Color32::LIGHT_RED, "Le manifeste doit fournir de 2 à 4 options.");
            } else {
                let mut correct_index = parameters.get("correctIndex").and_then(Value::as_u64).unwrap_or(0) as usize;
                correct_index = correct_index.min(options.len() - 1);
                ui.add_space(5.0);
                ui.label("Options · bonne réponse");
                let mut options_changed = false;
                for (index, option) in options.iter_mut().enumerate() {
                    let letter = char::from(b'A' + index as u8);
                    ui.horizontal(|ui| {
                        if ui.radio_value(&mut correct_index, index, "").changed() {
                            parameters.insert("correctIndex".into(), json!(correct_index));
                            changed = true;
                        }
                        ui.label(egui::RichText::new(letter.to_string()).small().color(TEXT_MUTED));
                        let limit = manifest.parameters.iter().find(|parameter| parameter.key == "options")
                            .and_then(|parameter| parameter.max_chars).unwrap_or(100);
                        options_changed |= ui.add(egui::TextEdit::singleline(option)
                            .desired_width(ui.available_width()).char_limit(limit)
                            .hint_text(format!("Choix {letter}"))).changed();
                    });
                }
                if options_changed {
                    parameters.insert("options".into(), json!(options));
                    changed = true;
                }
            }
        }

        if has_parameter("explanation") {
            changed |= template_text_parameter(ui, &instance.instance_id, manifest, &mut parameters, "explanation", "Explication", true);
        }

        if has_parameter("clueImage") || has_parameter("clueFlag") {
            ui.add_space(5.0);
            ui.label("Média de l’indice");
            let current_asset = parameters.get("clueImage").and_then(Value::as_str).map(str::to_owned);
            let current_flag = parameters.get("clueFlag").and_then(Value::as_str).unwrap_or("none").to_owned();
            let mut selection = current_asset.as_ref()
                .map(|asset_id| format!("asset:{asset_id}"))
                .or_else(|| (current_flag != "none").then(|| format!("flag:{current_flag}")))
                .unwrap_or_else(|| "none".to_owned());
            let selected_name = if let Some(asset_id) = current_asset.as_deref() {
                image_assets.iter().find(|asset| asset.asset_id == asset_id)
                    .map_or_else(|| "Image importée manquante".to_owned(), |asset| asset.name.clone())
            } else {
                match current_flag.as_str() {
                    "ghana" => "Drapeau CSS · Ghana".to_owned(),
                    "senegal" => "Drapeau CSS · Sénégal".to_owned(),
                    "nigeria" => "Drapeau CSS · Nigeria".to_owned(),
                    _ => "Aucun indice".to_owned(),
                }
            };
            egui::ComboBox::from_id_salt(("quiz-template-clue", instance.instance_id.as_str()))
                .selected_text(selected_name)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut selection, "none".to_owned(), "Aucun indice");
                    ui.selectable_value(&mut selection, "flag:ghana".to_owned(), "Drapeau CSS · Ghana");
                    ui.selectable_value(&mut selection, "flag:senegal".to_owned(), "Drapeau CSS · Sénégal");
                    ui.selectable_value(&mut selection, "flag:nigeria".to_owned(), "Drapeau CSS · Nigeria");
                    for asset in &image_assets {
                        ui.selectable_value(&mut selection, format!("asset:{}", asset.asset_id), &asset.name);
                    }
                });
            let (next_asset, next_flag) = if let Some(asset_id) = selection.strip_prefix("asset:") {
                (Some(asset_id.to_owned()), "none")
            } else if let Some(flag) = selection.strip_prefix("flag:") {
                (None, flag)
            } else {
                (None, "none")
            };
            if next_asset != current_asset {
                parameters.insert("clueImage".into(), next_asset.map_or(Value::Null, Value::String));
                changed = true;
            }
            if next_flag != current_flag.as_str() {
                parameters.insert("clueFlag".into(), Value::String(next_flag.to_owned()));
                changed = true;
            }
        }

        ui.add_space(5.0);
        ui.label("Couleurs");
        ui.horizontal_wrapped(|ui| {
            for (key, label) in [("backgroundColor", "Fond"), ("accentColor", "Accent"), ("secondaryColor", "Secondaire")] {
                if has_parameter(key) {
                    let mut color = parameters.get(key).and_then(Value::as_str).unwrap_or("#17212B").to_owned();
                    if template_color_field(ui, label, &mut color) {
                        parameters.insert(key.to_owned(), Value::String(color));
                        changed = true;
                    }
                }
            }
        });

        if has_parameter("durationSeconds") {
            let mut duration = parameters.get("durationSeconds").and_then(Value::as_u64).unwrap_or(u64::from(manifest.duration_seconds_default)) as u32;
            let [minimum, maximum] = manifest.duration_seconds_range;
            ui.add_space(5.0);
            ui.label("Durée globale");
            if ui.add(egui::Slider::new(&mut duration, minimum..=maximum).suffix(" s")).changed() {
                parameters.insert("durationSeconds".into(), json!(duration));
                changed = true;
            }
        }

        if has_parameter("ctaText") {
            changed |= template_text_parameter(ui, &instance.instance_id, manifest, &mut parameters, "ctaText", "Appel à l’action", false);
        }

        for parameter in manifest.parameters.iter().filter(|parameter| {
            parameter.kind == crate::editing_studio::TemplateParameterKind::Text
                && !matches!(
                    parameter.key.as_str(),
                    "subject" | "question" | "explanation" | "ctaText" | "clueFlag"
                )
        }) {
            changed |= template_text_parameter(
                ui,
                &instance.instance_id,
                manifest,
                &mut parameters,
                &parameter.key,
                &parameter.label,
                false,
            );
        }

        ui.add_space(8.0);
        detach = ui.button("Détacher en calques indépendants")
            .on_hover_text("Retire les métadonnées du gabarit et conserve tous les calques.")
            .clicked();
    });

    if changed {
        workspace.composition.update_template_instance_parameters(&instance.instance_id, &parameters);
    }
    if detach {
        workspace.composition.detach_template_instance(&instance.instance_id);
    }
}

fn template_text_parameter(
    ui: &mut egui::Ui,
    instance_id: &str,
    manifest: &TemplateManifest,
    parameters: &mut Map<String, Value>,
    key: &str,
    label: &str,
    multiline: bool,
) -> bool {
    let mut text = parameters.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
    let limit = manifest.parameters.iter().find(|parameter| parameter.key == key)
        .and_then(|parameter| parameter.max_chars).unwrap_or(2_000);
    ui.add_space(4.0);
    ui.label(label);
    let response = if multiline {
        ui.add(egui::TextEdit::multiline(&mut text).id_salt(("quiz-template", instance_id, key))
            .desired_rows(2).desired_width(ui.available_width()).char_limit(limit))
    } else {
        ui.add(egui::TextEdit::singleline(&mut text).id_salt(("quiz-template", instance_id, key))
            .desired_width(ui.available_width()).char_limit(limit))
    };
    if response.changed() {
        parameters.insert(key.to_owned(), Value::String(text));
        true
    } else {
        false
    }
}

fn template_color_field(ui: &mut egui::Ui, label: &str, color_hex: &mut String) -> bool {
    ui.label(label);
    let rgb = parse_color(color_hex).unwrap_or([23, 33, 43]);
    let mut color = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    if ui.color_edit_button_srgba(&mut color).changed() {
        *color_hex = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
        true
    } else {
        false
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
