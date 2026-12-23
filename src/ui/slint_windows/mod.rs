//! The Slint Issue and Templates windows. The app no longer opens them: they stay, with their tests, only until they are
//! rebuilt on GPUI.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::config::paths::AppPaths;
use crate::models::issue::IssueRecord;
use crate::services::watcher::Watcher;

pub mod issues;
pub mod templates;

slint::include_modules!();

pub struct SlintContext {
    pub paths: AppPaths,
    pub watcher: RefCell<Watcher>,
    pub issue_window: IssueWindow,
    pub templates_window: TemplatesWindow,
    pub listed_issues: RefCell<Vec<(String, IssueRecord)>>,
    pub shown_limit: Cell<usize>,
}

thread_local! {
    static CONTEXT: RefCell<Option<Rc<SlintContext>>> = const { RefCell::new(None) };
}

pub fn install(context: Rc<SlintContext>) {
    CONTEXT.with(|cell| *cell.borrow_mut() = Some(context));
    with_context(|context| {
        issues::wire(context);
        templates::wire(context);
    });
}

/// Runs `action` with the context. The `Rc` is cloned out first, so `action` may call `with_context` again.
pub fn with_context(action: impl FnOnce(&SlintContext)) {
    let context = CONTEXT.with(|cell| cell.borrow().clone());
    if let Some(context) = context {
        action(&context);
    }
}
