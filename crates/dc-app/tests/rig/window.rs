//! The rig's window and keyboard drivers: Tab and Enter, which control has focus, the focus
//! rings the last frame drew, the window buttons of each OS, and the window's size.
//!
//! Provenance: nothing here expects a value; the tests that use it take theirs from the mock
//! (`design/mock/index.html`, commit 6047e05).

use dc_app::window::Chrome;
use egui::{Key, Modifiers, Rect};
use egui_kittest::kittest::Queryable;

use super::Rig;

/// The accent the focus ring is drawn in, per theme: `--accent` in `design/mock/index.html:41`
/// (`#8090FF`, dark) and `:13` (`#4F5DFF`, light), commit 6047e05. `--focus` is `var(--accent)`
/// (:48).
pub const ACCENT_DARK: egui::Color32 = egui::Color32::from_rgb(0x80, 0x90, 0xFF);
/// See [`ACCENT_DARK`].
pub const ACCENT_LIGHT: egui::Color32 = egui::Color32::from_rgb(0x4F, 0x5D, 0xFF);

impl Rig {
    /// The rig with the window buttons of this OS.
    pub fn with_chrome(mut self, chrome: Chrome) -> Rig {
        self.harness.state_mut().set_chrome(chrome);
        self.settle_spinning();
        self
    }

    /// As [`Rig::with_chrome`], on a rig that is already built.
    pub fn harness_set_chrome(&mut self, chrome: Chrome) {
        self.harness.state_mut().set_chrome(chrome);
        self.settle_spinning();
    }

    /// Presses Tab and draws the frames that follow.
    pub fn press_tab(&mut self) {
        self.harness.key_press(Key::Tab);
        self.settle_spinning();
    }

    /// Presses Shift+Tab and draws the frames that follow.
    pub fn press_shift_tab(&mut self) {
        self.harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        self.settle_spinning();
    }

    /// Presses `key` and returns every viewport command the app sent while the next frames were
    /// drawn (a run of frames keeps only the last, so each is read).
    pub fn press_and_collect(&mut self, key: Key) -> Vec<egui::ViewportCommand> {
        // A key press is one frame per event and the harness keeps only the last frame's output,
        // so the key goes down, its frames are read, and then it comes up.
        self.harness.key_down(key);
        let sent = self.collect_commands();
        self.harness.key_up(key);
        self.harness.step();
        sent
    }

    /// Draws a few frames one by one and returns the viewport commands they sent.
    pub fn collect_commands(&mut self) -> Vec<egui::ViewportCommand> {
        let mut sent = Vec::new();
        for _ in 0..8 {
            self.harness.step();
            sent.extend(
                self.harness
                    .output()
                    .viewport_output
                    .get(&egui::ViewportId::ROOT)
                    .map_or_else(Vec::new, |v| v.commands.clone()),
            );
        }
        sent
    }

    /// Presses the primary pointer button at `at` (no release) and returns the viewport
    /// commands sent in the frames that follow.
    pub fn press_pointer_and_collect(&mut self, at: egui::Pos2) -> Vec<egui::ViewportCommand> {
        self.harness.hover_at(at);
        self.harness.step();
        self.harness.drag_at(at);
        self.collect_commands()
    }

    /// The accessible name of the control that has keyboard focus, `None` when none has, or the
    /// one that has is nameless (a drag region is).
    pub fn focused_label(&self) -> Option<String> {
        fn walk(node: egui_kittest::kittest::AccessKitNode<'_>) -> Option<String> {
            if node.is_focused() {
                return Some(node.label().unwrap_or_default());
            }
            node.children().find_map(walk)
        }
        // With nothing focused the accessibility tree still names its root; egui knows better.
        self.harness.ctx.memory(egui::Memory::focused)?;
        walk(self.harness.kittest_state().root())
    }

    /// The rectangle of the control that has keyboard focus, `None` when none has.
    pub fn focused_rect(&self) -> Option<Rect> {
        let id = self.harness.ctx.memory(egui::Memory::focused)?;
        self.harness.ctx.read_response(id).map(|r| r.rect)
    }

    /// Tabs through the page until focus is back where it started or `limit` stops were made,
    /// returning each stop's accessible name (the first stop first). A nameless stop is the empty
    /// string.
    pub fn tab_stops(&mut self, limit: usize) -> Vec<String> {
        let mut stops: Vec<String> = Vec::new();
        for _ in 0..limit {
            self.press_tab();
            let label = self.focused_label().unwrap_or_default();
            if stops.first() == Some(&label) {
                break;
            }
            stops.push(label);
        }
        stops
    }

    /// Clicks the text field with this label.
    pub fn click_field(&mut self, label: &str) {
        let role = egui::accesskit::Role::TextInput;
        self.harness.get_by_role_and_label(role, label).click();
        self.harness.run_steps(3);
    }

    /// Types `text` into the field that has the keyboard focus.
    pub fn type_text(&mut self, text: &str) {
        self.harness.event(egui::Event::Text(text.to_owned()));
        self.harness.run_steps(3);
    }

    /// The focus rings the last frame drew: 2 pt strokes of the accent with no fill, the shape
    /// the mock's `outline: 2px solid var(--focus)` has (`design/mock/index.html:92`).
    pub fn focus_rings(&self, accent: egui::Color32) -> Vec<Rect> {
        #[expect(
            clippy::wildcard_enum_match_arm,
            clippy::float_arithmetic,
            reason = "test support: only rectangles matter, whatever other shapes egui adds; a stroke width is compared in points"
        )]
        fn walk(shape: &egui::Shape, accent: egui::Color32, out: &mut Vec<Rect>) {
            match shape {
                egui::Shape::Vec(inner) => inner.iter().for_each(|s| walk(s, accent, out)),
                egui::Shape::Rect(r)
                    if (r.stroke.width - 2.0).abs() < f32::EPSILON
                        && r.stroke.color == accent
                        && r.fill == egui::Color32::TRANSPARENT
                        && r.stroke_kind == egui::StrokeKind::Middle =>
                {
                    out.push(r.rect);
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &self.harness.output().shapes {
            walk(&clipped.shape, accent, &mut out);
        }
        out
    }

    /// Tells the window it is maximised (or not), as the window system does.
    pub fn set_maximized(&mut self, on: bool) {
        self.harness
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .maximized = Some(on);
        self.settle_spinning();
    }

    /// Tells the window the monitor is `monitor` points big, with the app not yet fitted to it, and
    /// returns the viewport commands the next frames sent.
    pub fn report_monitor_before_fit(&mut self, monitor: egui::Vec2) -> Vec<egui::ViewportCommand> {
        self.harness.state_mut().set_fitted(false);
        let viewport = self
            .harness
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default();
        viewport.monitor_size = Some(monitor);
        viewport.inner_rect = Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1140.0, 780.0),
        ));
        self.collect_commands()
    }
}
