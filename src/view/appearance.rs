//! The appearance rows: palette presets, the colour editor and the interface font.

use super::*;
use crate::settings::{Preset, Role};
use rune::TextEdit;

/// The theme switch and the palette.
pub(crate) fn appearance_section(s: &State, p: &Pal, dark: bool) -> El {
    section(
        p,
        t!("Apariencia").as_ref(),
        vec![theme_row(s, p), palette_row(s, p, dark)],
    )
}

/// "Tema: Sistema | Claro | Oscuro", applied and saved on click.
fn theme_row(s: &State, p: &Pal) -> El {
    let chip = |key: &'static str, label: String, theme: settings::Theme| {
        pill(p, key, &label, s.settings.theme == theme).on_press(move |s: &mut State| {
            s.settings.theme = theme;
            s.settings.save();
        })
    };
    setting_row(
        p,
        t!("Tema").to_string(),
        None,
        pills(
            p,
            vec![
                chip("theme-system", t!("Sistema").to_string(), settings::Theme::System),
                chip("theme-light", t!("Claro").to_string(), settings::Theme::Light),
                chip("theme-dark", t!("Oscuro").to_string(), settings::Theme::Dark),
            ],
        ),
    )
}

/// The OLED switch; only drawn while the palette is dark.
fn oled_row(s: &State, p: &Pal) -> El {
    setting_row(
        p,
        t!("Modo OLED").to_string(),
        Some(t!("Fondos negros con el tema oscuro.").to_string()),
        switch(p, "theme-oled", s.settings.oled, t!("Modo OLED").to_string()),
    )
}

/// The preset swatches, as wide as the card allows.
fn palette_row(s: &State, p: &Pal, dark: bool) -> El {
    let mut swatches = row().w_full().gap(6.0).flex_wrap().items_center();
    for preset in Preset::ALL {
        swatches = swatches.child(swatch(s, dark, preset));
    }
    col()
        .w_full()
        .gap(6.0)
        .py(6.0)
        .child(text(t!("Paleta")).font(p.t(ROW_LABEL)).color(p.text))
        .child(swatches)
}

/// One preset, drawn in its own colours.
fn swatch(s: &State, dark: bool, preset: Preset) -> El {
    let v = preview(preset, dark, 1.0);
    let on = s.settings.preset == preset;
    el().key(preset.key())
        .role("radio")
        .label(preset.label())
        .checked(on)
        .w(83.0)
        .h(36.0)
        .radius(8.0)
        .fill(v.bg)
        .border(2.0, if on { v.accent } else { v.line })
        .hover_fill(v.group)
        .on_press(move |s: &mut State| {
            s.settings.preset = preset;
            s.settings.save();
        })
        .child(
            col()
                .w_full()
                .gap(2.0)
                .px(8.0)
                .py(5.0)
                .child(
                    text(preset.label())
                        .font(v.t(type_::SECTION))
                        .color(v.text)
                        .truncate(),
                )
                .child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .child(el().w(22.0).h(5.0).radius(3.0).fill(v.card))
                        .child(el().w(8.0).h(8.0).radius(4.0).fill(v.accent)),
                ),
        )
}

/// The colour editor: twelve fields, two to a row, and the surfaces switch.
pub(crate) fn colors_tab(s: &State, p: &Pal, dark: bool) -> El {
    let mut rows = Vec::new();
    for pair in Role::ALL.chunks(2) {
        let mut line = row().w_full().gap(14.0).items_center().py(8.0);
        for role in pair {
            line = line.child(color_field(s, p, *role));
        }
        rows.push(line);
    }
    if dark {
        rows.push(oled_row(s, p));
    }
    if !s.settings.colors.is_empty() {
        rows.push(note(
            p,
            t!("Los colores personalizados se aplican sobre la paleta.").to_string(),
        ));
    }
    rows.push(
        row()
            .w_full()
            .gap(12.0)
            .items_center()
            .py(8.0)
            .child(
                text(t!("Ajusta cada color de la paleta."))
                    .font(p.t(ROW_HINT))
                    .color(p.muted)
                    .grow(1.0)
                    .wrap(),
            )
            .child(
                quiet_button(p, "colors-reset", t!("Restablecer colores")).on_press(
                    |s: &mut State| {
                        s.settings.clear_colors();
                        s.seed_color_drafts();
                    },
                ),
            ),
    );
    section(p, t!("Colores").as_ref(), rows)
}

/// One colour: its swatch, its name and the hex the user types.
fn color_field(s: &State, p: &Pal, role: Role) -> El {
    let i = Role::ALL.iter().position(|r| *r == role).unwrap_or(0);
    row()
        .gap(7.0)
        .items_center()
        .grow(1.0)
        .min_w(0.0)
        .child(
            el().w(12.0)
                .h(12.0)
                .radius(3.0)
                .fill(p.get(role))
                .border(1.0, p.line),
        )
        .child(
            text(t!(role.label()))
                .font(p.t(ROW_LABEL))
                .color(p.text)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text_input(&s.color_drafts[i], type_::MONO_CAPTION)
                .key(format!("color-{}", role.key()))
                .label(t!(role.label()))
                .single_line()
                .w(94.0)
                .px(6.0)
                .py(3.0)
                .radius(5.0)
                .fill(p.deep)
                .border(1.0, p.line)
                .color(p.text)
                .placeholder(p.hex_of(role), p.muted)
                .on_edit(move |s: &mut State| &mut s.color_drafts[i]),
        )
}

/// The interface font: the family in force, and the button that opens the picker.
pub(crate) fn font_row(s: &State, p: &Pal) -> El {
    let shown = match &s.settings.font {
        Some(font) => font.clone(),
        None => t!("Integrada (Inter)").to_string(),
    };
    setting_row(
        p,
        t!("Fuente").to_string(),
        Some(shown),
        quiet_button(p, "font-open", t!("Cambiar…")).on_press(|s: &mut State| {
            s.font_query = TextEdit::new("");
            s.font_picker = true;
        }),
    )
}

/// Pushes the saved family to the window's font slots.
pub(crate) fn apply_font(s: &State, tx: &mut Tx) {
    tx.set_font_families(s.settings.sans(), s.settings.mono());
}

/// Whether the picker lists a name: installed vertical faces are hidden.
fn usable_font(name: &str) -> bool {
    !name.starts_with('@')
}

/// Whether a name answers the query, which is already lowercase and trimmed.
fn matches_font(query: &str, name: &str) -> bool {
    query.is_empty() || name.to_lowercase().contains(query)
}

/// The font picker, drawn in place of the tab's body: search, then the installed families.
pub(crate) fn font_picker_content(s: &State, p: &Pal, height: f32) -> El {
    let query = s.font_query.text.trim().to_lowercase();
    let families: Vec<&str> = rune::text::installed_families()
        .iter()
        .map(|family| family.name())
        .filter(|name| usable_font(name) && matches_font(&query, name))
        .collect();
    let mut rows = vec![font_choice(
        s,
        p,
        "font-integrated",
        t!("Integrada (Inter)").to_string(),
        None,
    )];
    for (i, name) in families.iter().enumerate() {
        rows.push(font_choice(
            s,
            p,
            &format!("font-{i}"),
            (*name).to_string(),
            Some((*name).to_string()),
        ));
    }
    col()
        .w_full()
        .h(height)
        .px(24.0)
        .py(20.0)
        .gap(12.0)
        .child(
            col()
                .gap(2.0)
                .child(text(t!("Fuente")).font(p.t(type_::TITLE)).color(p.text))
                .child(
                    text(t!("Las fuentes instaladas en el sistema."))
                        .font(p.t(ROW_HINT))
                        .color(p.muted)
                        .wrap(),
                ),
        )
        .child(
            text_input(&s.font_query, type_::BODY)
                .key("font-search")
                .label(t!("Buscar una fuente…"))
                .single_line()
                .w_full()
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(p.card)
                .border(1.0, p.line)
                .color(p.text)
                .placeholder(t!("Buscar una fuente…"), p.muted)
                .on_edit(|s: &mut State| &mut s.font_query),
        )
        .child(
            col()
                .w_full()
                .h((height - 116.0).max(120.0))
                .min_h(0.0)
                .gap(2.0)
                .padding(2.0)
                .scroll(ScrollSpec::default())
                .children(rows),
        )
}

/// One family in the picker's list.
fn font_choice(
    s: &State,
    p: &Pal,
    key: &str,
    label: String,
    family: Option<String>,
) -> El {
    let on = s.settings.font == family;
    el().key(key.to_string())
        .role("radio")
        .label(label.clone())
        .checked(on)
        .w_full()
        .px(10.0)
        .py(8.0)
        .radius(6.0)
        .fill(if on { p.accent.alpha(0.16) } else { Color::TRANSPARENT })
        .hover_fill(if on { p.accent.alpha(0.16) } else { p.group })
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.settings.font = family.clone();
            s.settings.save();
            apply_font(s, tx);
            s.font_picker = false;
        })
        .child(
            text(label)
                .font(p.t(type_::BODY))
                .color(if on { p.accent } else { p.text })
                .truncate(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_font_search_matches_any_part_of_the_name() {
        assert!(matches_font("", "Cascadia Code"));
        assert!(matches_font("casc", "Cascadia Code"));
        assert!(matches_font("code", "Cascadia Code"));
        assert!(!matches_font("inter", "Cascadia Code"));
    }

    #[test]
    fn vertical_faces_are_hidden_from_the_list() {
        assert!(!usable_font("@MS Gothic"));
        assert!(usable_font("MS Gothic"));
    }
}