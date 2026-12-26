//! The title row the app draws above a window's content on Linux, where the desktop draws none.
//!
//! Most window managers draw the title bar. GNOME's Wayland leaves it to the app
//! (`Decorations::Client`): only there is the row drawn, with the buttons on the sides the desktop is
//! set to, and strips along the window's edges that resize it.
#[cfg(not(target_os = "linux"))]
use gpui_kit::*;

/// `content` as it is: the system draws the title bar, or the traffic lights over it.
#[cfg(not(target_os = "linux"))]
pub fn wrap<E: IntoElement>(_t: &crate::theme::Theme, _window: &Window, _cx: &App, _title: impl FnOnce() -> String, content: E) -> E {
    content
}

#[cfg(target_os = "linux")]
pub use linux::wrap;

#[cfg(target_os = "linux")]
mod linux {
    use crate::theme::Theme;
    use crate::ui::a11y::Node;
    use crate::ui::kit::{self, Icon};
    use gpui_kit::prelude::*;
    use gpui_kit::*;

    const HEIGHT: f32 = 32.;
    /// How far in from a window's edge the pointer resizes it, and how far along from a corner it
    /// resizes both ways.
    const GRIP: f32 = 5.;
    const CORNER: f32 = 12.;

    /// `content` under the title row, or as it is where the desktop draws the title bar.
    pub fn wrap<E: IntoElement>(t: &Theme, window: &Window, cx: &App, title: impl FnOnce() -> String, content: E) -> AnyElement {
        let Decorations::Client { tiling } = window.window_decorations() else { return content.into_any_element() };
        if window.is_fullscreen() {
            return content.into_any_element();
        }
        let free = !window.is_maximized();
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(t.bg)
            .when(free, |d| d.border_1().border_color(t.border))
            .child(row(t, window, cx, title()))
            .child(div().flex_1().min_h_0().child(content))
            .when(free && window.is_resizable(), |d| d.children(edges(tiling)))
            .into_any_element()
    }

    fn row(t: &Theme, window: &Window, cx: &App, title: String) -> Stateful<Div> {
        // Quieter while another window is in use.
        let fg = if window.is_window_active() { t.text_2 } else { t.muted };
        let layout = cx.button_layout().unwrap_or_else(WindowButtonLayout::linux_default);
        let can = window.window_controls();
        let shown = |b: &WindowButton| match b {
            WindowButton::Minimize => can.minimize,
            WindowButton::Maximize => can.maximize && window.is_resizable(),
            WindowButton::Close => true,
        };
        let side = |buttons: [Option<WindowButton>; MAX_BUTTONS_PER_SIDE]| buttons.into_iter().flatten().filter(shown).map(|b| button(t, fg, window, b)).collect::<Vec<_>>();
        div()
            .id("caption")
            .flex()
            .flex_none()
            .items_center()
            .h(px(HEIGHT))
            .border_b_1()
            .border_color(t.border)
            .bg(t.panel_2)
            .on_mouse_down(MouseButton::Left, crate::settings::drag_window)
            .when(can.window_menu, |d| d.on_mouse_down(MouseButton::Right, |ev, window, _| window.show_window_menu(ev.position)))
            .children(side(layout.left))
            .child(div().flex_1().min_w_0().px(px(12.)).truncate().font_family(t.ui_font.clone()).text_size(px(12.)).text_color(fg).child(title))
            .children(side(layout.right))
    }

    fn button(t: &Theme, fg: Hsla, window: &Window, which: WindowButton) -> Stateful<Div> {
        let (id, label, icon) = match which {
            WindowButton::Minimize => ("caption-min", "Minimize", Icon::WindowMin),
            WindowButton::Maximize if window.is_maximized() => ("caption-restore", "Restore", Icon::WindowRestore),
            WindowButton::Maximize => ("caption-max", "Maximize", Icon::WindowMax),
            WindowButton::Close => ("caption-close", "Close", Icon::WindowClose),
        };
        let hover: Hsla = if which == WindowButton::Close { t.down_soft } else { t.tint };
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(46.))
            .h_full()
            .occlude()
            .hover(move |s| s.bg(hover))
            .node(Role::Button, label)
            .child(kit::icon(icon, 14., fg))
            .on_click(move |_, window, _| match which {
                WindowButton::Minimize => window.minimize_window(),
                WindowButton::Maximize => window.zoom_window(),
                WindowButton::Close => window.remove_window(),
            })
    }

    /// Strips over the window's edges that resize it, less those against a screen edge or another
    /// tiled window. Corners last, so they win over the edges they meet.
    fn edges(tiling: Tiling) -> Vec<Stateful<Div>> {
        use ResizeEdge::*;
        let (top, bottom, left, right) = (!tiling.top, !tiling.bottom, !tiling.left, !tiling.right);
        let strip = |id: &'static str, edge: ResizeEdge, cursor: CursorStyle| {
            div().id(id).absolute().occlude().cursor(cursor).on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                window.start_window_resize(edge);
            })
        };
        let (grip, corner) = (px(GRIP), px(CORNER));
        [
            top.then(|| strip("resize-top", Top, CursorStyle::ResizeUpDown).top_0().left_0().right_0().h(grip)),
            bottom.then(|| strip("resize-bottom", Bottom, CursorStyle::ResizeUpDown).bottom_0().left_0().right_0().h(grip)),
            left.then(|| strip("resize-left", Left, CursorStyle::ResizeLeftRight).left_0().top_0().bottom_0().w(grip)),
            right.then(|| strip("resize-right", Right, CursorStyle::ResizeLeftRight).right_0().top_0().bottom_0().w(grip)),
            (top && left).then(|| strip("resize-top-left", TopLeft, CursorStyle::ResizeUpLeftDownRight).top_0().left_0().w(corner).h(grip)),
            (top && right).then(|| strip("resize-top-right", TopRight, CursorStyle::ResizeUpRightDownLeft).top_0().right_0().w(corner).h(grip)),
            (bottom && left).then(|| strip("resize-bottom-left", BottomLeft, CursorStyle::ResizeUpRightDownLeft).bottom_0().left_0().size(corner)),
            (bottom && right).then(|| strip("resize-bottom-right", BottomRight, CursorStyle::ResizeUpLeftDownRight).bottom_0().right_0().size(corner)),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}
