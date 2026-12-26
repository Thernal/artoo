//! Settings → Appearance → Fonts and size's helpers (#24 A, `fonts.rs`): the faces a face's menu offers, a face's name and
//! family, and the line saying where the narrow layout folds at an interface size (`narrow`: the steps grow with it).

use super::narrow::{MENU, ROOM, SIDE};
use artoo_ui_kit::theme;

/// Faces a face's menu offers when they are installed; Other… lists every one. The defaults, Inter and JetBrains
/// Mono, are bundled (`BUNDLED`) and stand first as each list's default.
/// The interface's faces a menu offers, in The Design's 241 order: the system's, then a few installed; any other
/// is under Other….
pub const UI_FACES: [&str; 4] = [".SystemUIFont", "Helvetica Neue", "Avenir Next", "Georgia"];
pub const CODE_FACES: [&str; 5] = ["SF Mono", "Monaco", "Menlo", "Fira Code", "Courier New"];

/// Inter and JetBrains Mono, the interface's and the code's faces (Design's Linear foundation, #276), under the SIL
/// Open Font License (`assets/fonts/*/`): the weights the app draws, added to the text system before any window.
pub const BUNDLED: [&[u8]; 12] = [
    include_bytes!("../../assets/fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-Italic.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-Medium.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-SemiBoldItalic.ttf"),
    include_bytes!("../../assets/fonts/inter/Inter-Bold.ttf"),
    include_bytes!("../../assets/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../assets/fonts/jetbrains-mono/JetBrainsMono-Italic.ttf"),
    include_bytes!("../../assets/fonts/jetbrains-mono/JetBrainsMono-Medium.ttf"),
    include_bytes!("../../assets/fonts/jetbrains-mono/JetBrainsMono-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/jetbrains-mono/JetBrainsMono-SemiBoldItalic.ttf"),
    include_bytes!("../../assets/fonts/jetbrains-mono/JetBrainsMono-Bold.ttf"),
];

/// Adds the bundled faces to the text system, and gives the regular ones to the pictures' words (a diagram's).
pub fn add_bundled(cx: &mut gpui::App) {
    artoo_ui_kit::icons::set_faces(BUNDLED[0], BUNDLED[6]);
    let fonts = BUNDLED
        .iter()
        .map(|f| std::borrow::Cow::Borrowed(*f))
        .collect();
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        eprintln!("artoo: the bundled fonts: {e}");
    }
}

/// Where the menu folds, the side panel becomes a drawer, and the least the diff keeps before the side panel folds and
/// a tool window floats (#195), in window pixels, at interface size `ui_zoom` (%).
pub fn fold_widths(ui_zoom: u16) -> [u32; 3] {
    [MENU, SIDE, ROOM].map(|w| (w * f32::from(ui_zoom) / 100.).round() as u32)
}

/// `1472` as `1 472`.
pub fn grouped(n: u32) -> String {
    match n {
        0..1000 => n.to_string(),
        _ => format!("{} {:03}", n / 1000, n % 1000),
    }
}

/// The line under the rows: where the layout folds at this size.
pub fn fold_line(ui_zoom: u16) -> String {
    let [menu, side, room] = fold_widths(ui_zoom).map(grouped);
    match ui_zoom {
        100 => format!(
            "At 100 % the menu folds under {menu} px, the side panel under {side} or when the diff would keep less than {room}, then a tool window floats; at a larger size they come sooner."
        ),
        _ => format!(
            "At {ui_zoom} % the narrow layout comes {}, as the text needs {} room: the menu folds under {menu} px (1 280 at 100 %), the side panel under {side} or when the diff would keep less than {room}, then a tool window floats.",
            if ui_zoom > 100 { "sooner" } else { "later" },
            if ui_zoom > 100 { "more" } else { "less" },
        ),
    }
}

/// A face's menu: its default (None), those of `common` installed, and the chosen one.
pub fn short_list(
    common: &[&str],
    installed: &[String],
    chosen: Option<&str>,
) -> Vec<Option<String>> {
    let mut faces = vec![None];
    faces.extend(
        common
            .iter()
            // The system's own face (`.SystemUIFont`) is always there, under no listed name.
            .filter(|f| f.starts_with('.') || installed.iter().any(|i| i == *f))
            .map(|f| Some((*f).to_owned())),
    );
    if let Some(chosen) = chosen
        && !faces.iter().flatten().any(|f| f == chosen)
    {
        faces.push(Some(chosen.to_owned()));
    }
    faces
}

/// Every face installed, by family name; the system's hidden ones (`.SF NS`) left out.
pub fn installed(cx: &gpui::App) -> Vec<String> {
    cx.text_system()
        .all_font_names()
        .into_iter()
        .filter(|f| !f.starts_with('.'))
        .collect()
}

/// A face's name as a list says it: the system's face by that word, on a Mac the face it is (The Design's 241).
pub fn face_label(code: bool, face: Option<&str>) -> String {
    match (face, code) {
        (Some(".SystemUIFont"), _) if cfg!(target_os = "macos") => "System (SF Pro)".to_owned(),
        (Some(".SystemUIFont"), _) => "System".to_owned(),
        (Some(face), _) => face.to_owned(),
        (None, false) => theme::UI_FONT.to_owned(),
        (None, true) => theme::CODE_FONT.to_owned(),
    }
}

/// The family `face` is drawn in.
pub fn face_family(code: bool, face: Option<&str>) -> gpui::SharedString {
    match (face, code) {
        (Some(face), _) => face.to_owned().into(),
        (None, false) => theme::UI_FONT.into(),
        (None, true) => theme::CODE_FONT.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_folds_sooner_at_a_larger_interface_size() {
        assert_eq!(fold_widths(100), [1280, 1100, 480]);
        assert_eq!(fold_widths(115), [1472, 1265, 552]);
        assert!(fold_line(115).contains("under 1 472 px (1 280 at 100 %)"));
        assert!(fold_line(115).contains("the side panel under 1 265"));
        assert!(fold_line(90).contains("comes later"));
    }

    #[test]
    fn a_faces_menu_has_its_default_the_installed_ones_and_the_chosen() {
        let installed = ["Georgia".to_owned(), "Optima".to_owned()];
        let system = Some(".SystemUIFont".to_owned());
        assert_eq!(
            short_list(&UI_FACES, &installed, None),
            [None, system.clone(), Some("Georgia".to_owned())]
        );
        assert_eq!(
            short_list(&UI_FACES, &installed, Some("Optima")),
            [
                None,
                system,
                Some("Georgia".to_owned()),
                Some("Optima".to_owned())
            ]
        );
        assert_eq!(short_list(&UI_FACES, &installed, Some("Georgia")).len(), 3);
        assert_eq!(face_label(false, None), "Inter");
        assert!(face_label(false, Some(".SystemUIFont")).starts_with("System"));
    }
}
