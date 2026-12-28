//! Dragging a document tab to a new place in the tab strip, driven through egui headless: a drop
//! whose frame also reports the pointer gone, as a touch lift on OpenHarmony sends it, still moves
//! the tab where it was let go.

use egui::accesskit::Role;
use egui::{Event, Rect, pos2};
use figcraft_engine::Session;
use serde_json::json;

use crate::layers_drag_tests::Ui;

/// The tab bar rectangle of the tab labelled `label`.
fn tab_rect(u: &mut Ui, label: &str) -> Rect {
    u.ctx.enable_accesskit();
    u.frame(vec![]);
    let out = u.frame_output(vec![]);
    let nodes = out.platform_output.accesskit_update.expect("an AccessKit update").nodes;
    let bounds = nodes
        .into_iter()
        .map(|(_, n)| n)
        .find(|n| n.role() == Role::Tab && n.label() == Some(label))
        .and_then(|n| n.bounds())
        .unwrap_or_else(|| panic!("no tab named {label:?}"));
    Rect::from_min_max(pos2(bounds.x0 as f32, bounds.y0 as f32), pos2(bounds.x1 as f32, bounds.y1 as f32))
}

#[test]
fn a_tab_dropped_where_the_pointer_left_the_window_moves_there() {
    let mut u = Ui::new(Session::new());
    u.app.run("file.new", json!({"name": "Second"}));
    u.app.run("file.new", json!({"name": "Third"}));
    u.frame(vec![]);
    let uids: Vec<u64> = u.app.session.docs.iter().map(|d| d.uid).collect();
    let names: Vec<String> = u.app.session.docs.iter().map(|d| d.doc.name.clone()).collect();
    assert!(uids.len() >= 3, "three open documents");
    let (first, last) = (tab_rect(&mut u, &names[0]), tab_rect(&mut u, &names[uids.len() - 1]));
    let from = pos2(first.min.x + 20.0, first.center().y);
    let to = pos2(last.max.x - 10.0, last.center().y);
    u.button(from, true);
    for k in 1..=6 {
        let p = from + (to - from) * (k as f32 / 6.0);
        u.frame(vec![Event::PointerMoved(p)]);
    }
    // A touch lift: the button release and the pointer leaving arrive in the same frame.
    let release = Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() };
    u.frame(vec![release, Event::PointerGone]);
    u.frame(vec![]);
    let after: Vec<u64> = u.app.session.docs.iter().map(|d| d.uid).collect();
    assert_eq!(after.len(), uids.len());
    assert_ne!(after, uids, "the dragged tab moved");
    assert_eq!(after.last(), Some(&uids[0]), "the tab dropped past the last one now comes after it");
    assert_eq!(after[..uids.len() - 1], uids[1..], "the other tabs keep their order");
}
