//! The pages, panels and dialogs of the main window. See `app.rs` for how they fit together.
pub mod a11y;
pub mod arrange;
pub mod attach;
pub mod backlog;
pub mod backlog_closed;
pub mod board;
pub mod caption;
pub mod days;
pub mod goal;
pub mod goal_card;
pub mod goals;
pub mod goals_page;
pub mod grid;
pub mod health;
pub mod home;
pub mod hours;
pub mod phones;
pub mod idea;
pub mod ideas;
pub mod issue_panel;
pub mod focus;
pub mod kit;
pub mod md;
pub mod paged;
pub mod modals;
pub mod motion;
pub mod projects;
pub mod recap;
pub mod prwatch;
pub mod lines;
pub mod releases;
pub mod review;
pub mod search;
pub mod select;
pub mod side_icon;
pub mod sidebar;
pub mod status;
pub mod stop;
pub mod task_panel;
pub mod text_input;
pub mod widgets;

/// Both the same answer, or both none: what a page built from one still holds for the other.
pub fn same<T>(a: &Option<std::rc::Rc<T>>, b: &Option<std::rc::Rc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => std::rc::Rc::ptr_eq(a, b),
        (a, b) => a.is_none() && b.is_none(),
    }
}
