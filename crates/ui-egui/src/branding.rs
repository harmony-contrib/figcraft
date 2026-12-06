//! Identity supplied by an embedding application; document formats and credits stay upstream.

use crate::{FigApp, theme};

#[derive(Clone, Copy, Debug)]
pub struct Branding {
    pub name: &'static str,
    pub icon_png: &'static [u8],
    pub attribution: &'static str,
}

impl FigApp {
    /// The distribution's name, independent of the document format.
    pub fn display_name(&self) -> &'static str {
        self.services.branding().map_or_else(crate::channel::name, |brand| brand.name)
    }

    /// Preserve translated wording around the host's name.
    pub(crate) fn brand_label(&self, translated: &str) -> String {
        self.services.branding().map_or_else(|| translated.to_owned(), |brand| translated.replace("FigCraft", brand.name))
    }
}

pub(crate) fn paint_name(painter: &egui::Painter, at: egui::Pos2, size: f32, t: &theme::Tokens, branding: Option<Branding>) {
    if let Some(brand) = branding {
        painter.text(at, egui::Align2::LEFT_CENTER, brand.name, theme::semibold(size), t.text);
    } else {
        theme::paint_wordmark(painter, at, size, t);
    }
}

pub(crate) fn paint_icon(ui: &egui::Ui, rect: egui::Rect, branding: Option<Branding>) {
    let Some(brand) = branding else {
        theme::paint_app_icon(ui, rect);
        return;
    };
    // Static assets have stable addresses; distinct hosts sharing a context keep distinct icons.
    let key = egui::Id::unique(("host-brand", brand.icon_png.as_ptr(), brand.icon_png.len()));
    let texture = ui.ctx().data(|d| d.get_temp::<Option<egui::TextureHandle>>(key)).unwrap_or_else(|| {
        let texture = decode_icon(brand.icon_png).map(|image| ui.ctx().load_texture("host-brand", image, egui::TextureOptions::LINEAR));
        ui.ctx().data_mut(|d| d.insert_temp(key, texture.clone()));
        texture
    });
    if let Some(texture) = texture {
        ui.painter().image(texture.id(), rect, egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    }
}

fn decode_icon(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader.decode().ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NoServices, Services, layers_drag_tests::Ui, live_tests};
    use figcraft_engine::Session;
    use serde_json::json;

    struct Host;
    impl Services for Host {
        fn branding(&self) -> Option<Branding> {
            Some(Branding { name: "Framune", icon_png: b"invalid", attribution: "Independent adaptation. MIT OR Apache-2.0." })
        }
    }

    #[test]
    fn host_name_reaches_titles_and_translated_labels_without_changing_documents() {
        let mut app = FigApp::new(Session::empty(), Box::new(Host));
        assert_eq!(app.framework_host.app().name, "Framune");
        assert_eq!(app.framework_host.icon_png(), Some(b"invalid".as_slice()));
        assert_eq!(app.title(), "Framune");
        assert_eq!(crate::windows::list(&app)[0]["title"], "Framune");
        assert_eq!(app.brand_label("关于 FigCraft"), "关于 Framune");
        let rows = crate::menus::palette_sections(&app, "Framune", crate::menus::PaletteTab::All);
        assert!(rows.iter().flat_map(|(_, rows)| rows).any(|row| row.key == "command:help.about" && row.label == "About Framune"));
        app.session.execute("file.new", &json!({})).unwrap();
        assert!(app.title().ends_with(" – Framune"));
        let name = app.session.doc().unwrap().name.clone();
        app.services = Box::new(NoServices);
        assert!(app.title().ends_with(" – FigCraft"));
        assert_eq!(app.session.doc().unwrap().name, name);
    }

    #[test]
    fn home_and_about_show_host_identity_and_keep_contributor_tabs() {
        let mut u = Ui::new(Session::empty());
        u.app.services = Box::new(Host);
        let shapes = live_tests::flat(&u.frame_output(vec![]).shapes);
        assert!(live_tests::has_text(&shapes, "Framune"));
        u.app.ui.about = true;
        u.frame(vec![]);
        let shapes = live_tests::flat(&u.frame_output(vec![]).shapes);
        for text in ["About Framune", "Independent adaptation. MIT OR Apache-2.0.", "Contributors", "Models"] {
            assert!(live_tests::has_text(&shapes, text), "missing {text}");
        }
        assert!(!live_tests::has_text(&shapes, "getartcraft.com/apps/figcraft"));
    }

    #[test]
    fn host_icons_are_bounded_and_cached_independently() {
        use image::ImageEncoder;
        let png = |rgba: &[u8], width| {
            let mut bytes = Vec::new();
            image::codecs::png::PngEncoder::new(&mut bytes).write_image(rgba, width, 1, image::ExtendedColorType::Rgba8).unwrap();
            bytes
        };
        assert!(decode_icon(b"invalid").is_none());
        assert!(decode_icon(&png(&vec![0; 1025 * 4], 1025)).is_none());
        let a = Branding { name: "A", icon_png: Box::leak(png(&[255, 0, 0, 255], 1).into_boxed_slice()), attribution: "" };
        let b = Branding { icon_png: Box::leak(png(&[0, 0, 255, 255], 1).into_boxed_slice()), ..a };
        let ctx = egui::Context::default();
        let frame = || {
            ctx.run_ui(Default::default(), |ui| {
                for brand in [a, b] {
                    paint_icon(ui, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(16.0, 16.0)), Some(brand));
                }
            })
        };
        let first = frame();
        let ids: Vec<_> = live_tests::flat(&first.shapes)
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Mesh(mesh) => Some(mesh.texture_id),
                _ => None,
            })
            .collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        assert!(frame().textures_delta.set.is_empty());
    }
}
