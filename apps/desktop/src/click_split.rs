//! Gives a button release that arrives in the same pass as its press to the next pass.
//!
//! A dwell click posts the press and the release back to back, and egui-winit batches both
//! into one `RawInput`. egui 0.37 then sees no drag (a drag-only `Slider` keeps its value) and
//! only `Sense::click` widgets react (v0.4.1 A2, S2). A physical click spans passes, so the
//! release waits for the next pass of the same window (viewport) and egui sees a dwell click
//! as it sees a physical one. Widgets stay unchanged: their focus, Escape, touch and drag
//! handling is egui's own.
//!
//! An egui [`Plugin`](egui::Plugin) rather than `eframe::App::raw_input_hook`: the app hook
//! does not run for immediate viewports (Options), the plugin runs in every `begin_pass`,
//! including in `egui_kittest`.

use std::collections::HashMap;

use eframe::egui::{self, Event, RawInput, ViewportId};

/// Held events per viewport. Delivered on that viewport's next pass however late (a dropped
/// release would leave egui's button down).
#[derive(Default)]
pub struct ClickSplit {
    held: HashMap<ViewportId, Vec<Event>>,
}

/// Registers the plugin on `ctx`. Call once per context (app start, each test harness).
pub fn install(ctx: &egui::Context) {
    ctx.add_plugin(ClickSplit::default());
}

impl ClickSplit {
    /// Prepends this viewport's held events, then holds back the first release that follows
    /// a press of the same button in this pass, and everything after it. Returns true when
    /// events were held.
    fn split(&mut self, input: &mut RawInput) -> bool {
        let id = input.viewport_id;
        // A window closed with events held (Options closed in the pass of a dwell click):
        // egui dropped its state, so its held release must not reach the reopened window.
        if !input.viewports.is_empty() {
            self.held.retain(|v, _| input.viewports.contains_key(v));
        }
        if let Some(mut held) = self.held.remove(&id) {
            held.append(&mut input.events);
            input.events = held;
        }
        let Some(at) = same_pass_release(&input.events) else {
            return false;
        };
        self.held.insert(id, input.events.split_off(at));
        true
    }
}

/// Index of the first button release whose press came earlier in `events`.
fn same_pass_release(events: &[Event]) -> Option<usize> {
    let mut pressed: Vec<egui::PointerButton> = Vec::new();
    for (i, e) in events.iter().enumerate() {
        if let Event::PointerButton {
            button, pressed: p, ..
        } = e
        {
            if *p {
                pressed.push(*button);
            } else if pressed.contains(button) {
                return Some(i);
            }
        }
    }
    None
}

impl egui::Plugin for ClickSplit {
    fn debug_name(&self) -> &'static str {
        "ClickSplit"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut RawInput) {
        if self.split(input) {
            ctx.request_repaint_of(input.viewport_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(pressed: bool) -> Event {
        Event::PointerButton {
            pos: egui::pos2(10.0, 10.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Input as eframe gives it while both windows are open.
    fn input(id: ViewportId, events: Vec<Event>) -> RawInput {
        let mut i = RawInput {
            viewport_id: id,
            events,
            ..Default::default()
        };
        i.viewports
            .insert(ViewportId::from_hash_of("options"), Default::default());
        i
    }

    const MOVE: Event = Event::PointerMoved(egui::pos2(10.0, 10.0));

    #[test]
    fn a_same_pass_release_and_what_follows_wait_for_the_next_pass() {
        let mut s = ClickSplit::default();
        let key = Event::Text("a".into());
        let mut first = input(
            ViewportId::ROOT,
            vec![MOVE, button(true), button(false), key.clone()],
        );
        assert!(s.split(&mut first));
        assert_eq!(first.events, vec![MOVE, button(true)]);

        let mut second = input(ViewportId::ROOT, vec![MOVE]);
        assert!(!s.split(&mut second));
        assert_eq!(second.events, vec![button(false), key, MOVE]);
    }

    #[test]
    fn a_release_whose_press_came_in_an_earlier_pass_is_not_held() {
        let mut s = ClickSplit::default();
        let mut i = input(ViewportId::ROOT, vec![MOVE, button(false)]);
        assert!(!s.split(&mut i));
        assert_eq!(i.events, vec![MOVE, button(false)]);
    }

    #[test]
    fn a_different_button_does_not_pair() {
        let mut s = ClickSplit::default();
        let secondary = Event::PointerButton {
            pos: egui::pos2(10.0, 10.0),
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut i = input(ViewportId::ROOT, vec![button(true), secondary.clone()]);
        assert!(!s.split(&mut i));
        assert_eq!(i.events, vec![button(true), secondary]);
    }

    #[test]
    fn two_clicks_in_one_pass_take_three_passes() {
        let mut s = ClickSplit::default();
        let click = [button(true), button(false)];
        let mut a = input(ViewportId::ROOT, [click.clone(), click].concat());
        assert!(s.split(&mut a));
        assert_eq!(a.events, vec![button(true)]);
        let mut b = input(ViewportId::ROOT, vec![]);
        assert!(s.split(&mut b));
        assert_eq!(b.events, vec![button(false), button(true)]);
        let mut c = input(ViewportId::ROOT, vec![]);
        assert!(!s.split(&mut c));
        assert_eq!(c.events, vec![button(false)]);
    }

    #[test]
    fn held_events_stay_with_their_window() {
        let mut s = ClickSplit::default();
        let options = ViewportId::from_hash_of("options");
        let mut a = input(options, vec![button(true), button(false)]);
        assert!(s.split(&mut a));

        let mut root = input(ViewportId::ROOT, vec![MOVE]);
        s.split(&mut root);
        assert_eq!(root.events, vec![MOVE]);

        let mut b = input(options, vec![]);
        s.split(&mut b);
        assert_eq!(b.events, vec![button(false)]);
    }

    #[test]
    fn events_held_for_a_closed_window_are_dropped() {
        let mut s = ClickSplit::default();
        let options = ViewportId::from_hash_of("options");
        let mut a = input(options, vec![button(true), button(false)]);
        assert!(s.split(&mut a));

        // The root's next pass no longer lists Options.
        let mut root = input(ViewportId::ROOT, vec![MOVE]);
        root.viewports.remove(&options);
        s.split(&mut root);

        let mut reopened = input(options, vec![MOVE]);
        s.split(&mut reopened);
        assert_eq!(reopened.events, vec![MOVE]);
    }
}
