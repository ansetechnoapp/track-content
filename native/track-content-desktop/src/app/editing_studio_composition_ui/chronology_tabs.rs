use super::*;

#[derive(Clone, Copy)]
enum ChronologyAction {
    Rename,
    Duplicate,
    Pin,
    Delete,
}

pub(super) fn chronology_tabs_bar(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
) -> egui::Rect {
    let compositions = workspace.composition.compositions.clone();
    let has_tabs = compositions.len() >= 2;
    let width = ui.available_width();
    let tab_layouts = if has_tabs {
        compositions
            .iter()
            .enumerate()
            .map(|(index, composition)| {
                let is_active = workspace
                    .composition
                    .active
                    .as_ref()
                    .is_some_and(|active| active.composition_id == composition.composition_id);
                let display_name = workspace
                    .composition
                    .chronology_display_name(&composition.composition_id);
                let pinned = index == 0;
                let menu_width = if is_active { 20.0 } else { 0.0 };
                let pin_width = if pinned { 17.0 } else { 8.0 };
                let tab_width =
                    (display_name.chars().count() as f32 * 7.2 + pin_width + menu_width + 18.0)
                        .clamp(106.0, 220.0);
                (composition, display_name, is_active, pinned, tab_width)
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let item_spacing = ui.spacing().item_spacing.x;
    let content_width = tab_layouts.iter().map(|tab| tab.4).sum::<f32>()
        + item_spacing * tab_layouts.len().saturating_sub(1) as f32;
    let tabs_width = (width - 38.0).max(0.0);
    let has_overflow = content_width > (tabs_width - 6.0).max(0.0);
    let bar_height = if has_overflow { 36.0 } else { 28.0 };
    let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(width, bar_height), egui::Sense::hover());
    ui.painter()
        .rect_filled(bar_rect, egui::CornerRadius::ZERO, STRIP());
    ui.painter().line_segment(
        [bar_rect.left_bottom(), bar_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    let mut tabs_container = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-chronology-tabs")
            .max_rect(egui::Rect::from_min_max(
                bar_rect.min + egui::vec2(3.0, 1.0),
                egui::pos2((bar_rect.right() - 35.0).max(bar_rect.left()), bar_rect.bottom() - 1.0),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    tabs_container.set_clip_rect(bar_rect);
    let create_rect = egui::Rect::from_min_max(
        egui::pos2((bar_rect.right() - 32.0).max(bar_rect.left()), bar_rect.top() + 1.0),
        egui::pos2(bar_rect.right() - 2.0, bar_rect.bottom() - 1.0),
    );
    let mut create_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-chronology-create")
            .max_rect(create_rect)
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    let create_enabled = workspace.composition.can_create_chronology();
    let create_response = create_ui
        .add_enabled(create_enabled, egui::Button::new("+"))
        .on_hover_text("Créer une chronologie");
    if create_response.clicked() {
        workspace.composition.create_new_chronology();
    }
    let active_id = workspace
        .composition
        .active
        .as_ref()
        .map(|active| active.composition_id.clone())
        .unwrap_or_default();
    let scroll_signature = (
        active_id,
        tab_layouts
            .iter()
            .map(|(composition, display_name, _, _, _)| {
                (composition.composition_id.clone(), display_name.clone())
            })
            .collect::<Vec<_>>(),
        width.to_bits(),
    );
    let scroll_anchor_id = egui::Id::new("studio-chronology-tabs-scroll-anchor");
    let should_scroll_to_active = ctx.data(|data| {
        data.get_temp::<(String, Vec<(String, String)>, u32)>(scroll_anchor_id)
            .as_ref()
            != Some(&scroll_signature)
    });
    let mut requested_active_scroll = false;
    egui::ScrollArea::horizontal()
        .id_salt("studio-chronology-tabs-scroll")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(&mut tabs_container, |scroll_ui| {
            scroll_ui.horizontal(|tabs_ui| {
                for (index, (composition, display_name, is_active, pinned, tab_width)) in
                    tab_layouts.iter().enumerate()
                {
                    let (tab_rect, tab_response) = tabs_ui
                        .allocate_exact_size(egui::vec2(*tab_width, 27.0), egui::Sense::click());
                    if *is_active {
                        tabs_ui.painter().rect_filled(
                            tab_rect,
                            egui::CornerRadius {
                                nw: 5,
                                ne: 5,
                                sw: 0,
                                se: 0,
                            },
                            PANEL_RAISED(),
                        );
                    } else if tab_response.hovered() {
                        tabs_ui
                            .painter()
                            .rect_filled(tab_rect, egui::CornerRadius::same(4), HOVER());
                    }
                    let label_color = if *is_active { TEXT() } else { TEXT_MUTED() };
                    let mut text_left = tab_rect.left() + 9.0;
                    if *pinned {
                        let center = egui::pos2(text_left + 5.0, tab_rect.center().y);
                        let pin_stroke = egui::Stroke::new(1.3, label_color);
                        tabs_ui.painter().line_segment(
                            [
                                center + egui::vec2(-3.5, -4.0),
                                center + egui::vec2(3.5, -4.0),
                            ],
                            pin_stroke,
                        );
                        tabs_ui.painter().line_segment(
                            [
                                center + egui::vec2(-2.7, -3.0),
                                center + egui::vec2(2.7, 0.5),
                            ],
                            pin_stroke,
                        );
                        tabs_ui.painter().line_segment(
                            [
                                center + egui::vec2(0.0, 0.0),
                                center + egui::vec2(-1.5, 4.0),
                            ],
                            pin_stroke,
                        );
                        text_left += 15.0;
                    }
                    let text_right = tab_rect.right() - if *is_active { 27.0 } else { 8.0 };
                    let label_width = (text_right - text_left).max(0.0);
                    let font = ui_font(ctx, 12.0);
                    let (label, truncated) = fit_tab_label(
                        tabs_ui.painter(),
                        display_name,
                        font.clone(),
                        label_color,
                        label_width,
                    );
                    tabs_ui.painter().text(
                        egui::pos2(text_left, tab_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        font,
                        label_color,
                    );

                    let tab_response = if truncated {
                        tab_response.on_hover_text(display_name.clone())
                    } else {
                        tab_response
                    };
                    let mut action = None;
                    tab_response.context_menu(|menu| {
                        action = chronology_menu(menu, index, compositions.len());
                    });
                    if *is_active {
                        let menu_rect = egui::Rect::from_center_size(
                            egui::pos2(tab_rect.right() - 13.0, tab_rect.center().y),
                            egui::vec2(18.0, 18.0),
                        );
                        let menu_response = tabs_ui.interact(
                            menu_rect,
                            egui::Id::new((
                                "studio-chronology-menu",
                                composition.composition_id.as_str(),
                            )),
                            egui::Sense::click(),
                        );
                        tabs_ui.painter().text(
                            menu_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "≡",
                            ui_font(ctx, 16.0),
                            label_color,
                        );
                        menu_response
                            .clone()
                            .on_hover_text("Actions de cette chronologie");
                        egui::Popup::menu(&menu_response).show(|menu| {
                            action = chronology_menu(menu, index, compositions.len());
                        });
                        let pointer_on_menu = ctx
                            .input(|input| input.pointer.interact_pos())
                            .is_some_and(|position| menu_rect.contains(position));
                        if tab_response.clicked() && !pointer_on_menu {
                            workspace
                                .composition
                                .select_composition(&composition.composition_id);
                        }
                        if should_scroll_to_active {
                            tabs_ui.scroll_to_rect(tab_rect, Some(egui::Align::Center));
                            requested_active_scroll = true;
                        }
                    } else if tab_response.clicked() {
                        workspace
                            .composition
                            .select_composition(&composition.composition_id);
                    }
                    match action {
                        Some(ChronologyAction::Rename) => workspace
                            .composition
                            .begin_chronology_rename(&composition.composition_id),
                        Some(ChronologyAction::Duplicate) => {
                            workspace
                                .composition
                                .duplicate_chronology(&composition.composition_id);
                        }
                        Some(ChronologyAction::Pin) => {
                            workspace
                                .composition
                                .set_primary_chronology(&composition.composition_id);
                        }
                        Some(ChronologyAction::Delete) => {
                            workspace
                                .composition
                                .delete_chronology(&composition.composition_id);
                        }
                        None => {}
                    }
                }
            });
        });
    ctx.data_mut(|data| data.insert_temp(scroll_anchor_id, scroll_signature));
    if requested_active_scroll {
        ctx.request_repaint();
    }
    bar_rect
}

fn fit_tab_label(
    painter: &egui::Painter,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
    max_width: f32,
) -> (String, bool) {
    let measure = |candidate: String| {
        painter
            .layout_no_wrap(candidate, font.clone(), color)
            .size()
            .x
    };
    if measure(text.to_owned()) <= max_width {
        return (text.to_owned(), false);
    }
    let ellipsis = "…";
    if measure(ellipsis.to_owned()) > max_width {
        return (String::new(), true);
    }
    let mut visible = String::new();
    for character in text.chars() {
        let mut candidate = visible.clone();
        candidate.push(character);
        candidate.push_str(ellipsis);
        if measure(candidate) > max_width {
            break;
        }
        visible.push(character);
    }
    visible.push_str(ellipsis);
    (visible, true)
}

fn chronology_menu(
    ui: &mut egui::Ui,
    index: usize,
    chronology_count: usize,
) -> Option<ChronologyAction> {
    let mut action = None;
    if ui.button("Renommer…").clicked() {
        action = Some(ChronologyAction::Rename);
        ui.close();
    }
    if ui.button("Dupliquer la chronologie").clicked() {
        action = Some(ChronologyAction::Duplicate);
        ui.close();
    }
    if ui
        .add_enabled(
            index > 0,
            egui::Button::new("Définir comme chronologie principale"),
        )
        .clicked()
    {
        action = Some(ChronologyAction::Pin);
        ui.close();
    }
    ui.separator();
    if ui
        .add_enabled(
            chronology_count > 1,
            egui::Button::new("Supprimer la chronologie"),
        )
        .clicked()
    {
        action = Some(ChronologyAction::Delete);
        ui.close();
    }
    action
}

pub(super) fn chronology_rename_dialog(
    ctx: &egui::Context,
    composition: &mut CompositionEditorState,
) {
    let Some(target_id) = composition.chronology_rename_target.clone() else {
        return;
    };
    let name = composition.chronology_display_name(&target_id);
    let mut open = true;
    let mut submit = false;
    let mut cancel = false;
    egui::Window::new("Renommer la chronologie")
        .id(egui::Id::new((
            "studio-chronology-rename",
            target_id.as_str(),
        )))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(format!("Nouveau nom de « {name} »"));
            let response = ui.text_edit_singleline(&mut composition.chronology_rename_draft);
            let invalid = composition.chronology_rename_draft.trim().is_empty()
                || composition.chronology_rename_draft.trim().chars().count() > 80;
            if invalid {
                ui.colored_label(ERROR(), "Saisis un nom de 1 à 80 caractères.");
            }
            let enter =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!invalid, egui::Button::new("Valider"))
                    .clicked()
                    || (!invalid && enter)
                {
                    submit = true;
                }
                if ui.button("Annuler").clicked() {
                    cancel = true;
                }
            });
        });
    if cancel || !open {
        composition.cancel_chronology_rename();
    } else if submit {
        composition.finish_chronology_rename();
    }
}
