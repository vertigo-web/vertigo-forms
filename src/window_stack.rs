//! The windows over the whole page, [`Modal`](crate::Modal) and [`PhotoPopup`](crate::PhotoPopup):
//! the one opened last is on top and has the keys, the keyboard stays in it, and the page under
//! them doesn't scroll while any is open. A window opened from another, f. ex. a photo of
//! a gallery in a `Modal`, is on top of it till it closes.

use std::cell::{Cell, RefCell};

use vertigo::{DomElementRef, DomNode, JsJson, css, dom, js};

thread_local! {
    static NEXT_NUMBER: Cell<u64> = const { Cell::new(0) };
}

/// The number of a window, different in every window opened: in [`OPEN`], and in the id of the
/// title of a `Modal`, which names it for a screen reader.
pub(crate) fn next_number() -> u64 {
    NEXT_NUMBER.with(|next| next.replace(next.get() + 1))
}

/// The style of the page's root element that keeps it from scrolling under the windows.
const OVERFLOW: &str = "overflow";
/// Keeps the room of the page's scrollbar, so the page doesn't move when the scrollbar goes.
const SCROLLBAR_GUTTER: &str = "scrollbar-gutter";

thread_local! {
    /// The windows open, the last one on top, and the page's own style the first of them
    /// replaced, given back when the last one closes.
    static OPEN: RefCell<Open> = const {
        RefCell::new(Open {
            windows: Vec::new(),
            replaced: Vec::new(),
        })
    };
}

struct Open {
    /// The number of each window.
    windows: Vec<u64>,
    replaced: Vec<(&'static str, JsJson)>,
}

/// A window open, on top of those opened before it, till dropped. The page doesn't scroll while
/// any is open.
pub(crate) struct Opened(u64);

impl Opened {
    pub(crate) fn new(number: u64) -> Self {
        OPEN.with_borrow_mut(|open| {
            if open.windows.is_empty() {
                open.replaced = lock_page();
            }
            open.windows.push(number);
        });
        Self(number)
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        OPEN.with_borrow_mut(|open| {
            open.windows.retain(|number| *number != self.0);
            if open.windows.is_empty() {
                unlock_page(std::mem::take(&mut open.replaced));
            }
        });
    }
}

/// Whether the window of `number` is on top. The keys of the page go to every window open, each
/// listening on the document since it opened, so each takes only those that come while it's on
/// top. The one under hears a key first, while the one opened over it is still on top, so
/// a window closed by a key doesn't leave it to the one under.
pub(crate) fn is_top(number: u64) -> bool {
    OPEN.with_borrow(|open| open.windows.last() == Some(&number))
}

/// Two stops of the keyboard, to go right before a window and right after it, which catch the
/// focus leaving it and send it round. Tab past the last element of the window, `last`, comes to
/// the stop after it, which sends the focus to `first`, and Shift+Tab past the first element to
/// the stop before it, which sends the focus to `last`.
///
/// The stops have no size and stand in the corner of the browser's window, out of the page's flow,
/// so wherever they are, f. ex. among the items of a flex container, they move nothing around
/// them, and the page doesn't scroll to them.
pub(crate) fn keyboard_stops(first: DomElementRef, last: DomElementRef) -> (DomNode, DomNode) {
    let stop = |to: DomElementRef| {
        let on_focus = move || {
            js! { #to.focus() };
        };
        dom! {
            <span
                css={css! {"position: fixed; top: 0; left: 0;"}}
                tabindex="0"
                on_focus={on_focus}
            />
        }
    };
    (stop(last), stop(first))
}

/// Keeps the page from scrolling, keeping the room of its scrollbar. Gives back the style of the
/// page's root element it replaced.
fn lock_page() -> Vec<(&'static str, JsJson)> {
    let replaced = [OVERFLOW, SCROLLBAR_GUTTER]
        .map(|name| (name, page_style(name)))
        .into();
    if has_scrollbar() {
        set_page_style(SCROLLBAR_GUTTER, "stable".into());
    }
    set_page_style(OVERFLOW, "hidden".into());
    replaced
}

fn unlock_page(replaced: Vec<(&'static str, JsJson)>) {
    for (name, value) in replaced {
        set_page_style(name, value);
    }
}

/// The page's scrollbar takes room of the window, which a scrollbar over the page doesn't.
fn has_scrollbar() -> bool {
    let inner = js! { window.innerWidth };
    let client = js! { document.documentElement.clientWidth };
    match (inner, client) {
        (JsJson::Number(inner), JsJson::Number(client)) => inner.0 > client.0,
        _ => false,
    }
}

/// The style of the page's root element set in its `style` attribute.
fn page_style(name: &str) -> JsJson {
    js! { document.documentElement.style.getPropertyValue(name) }
}

/// Sets the style of the page's root element, or takes it away with an empty string.
fn set_page_style(name: &str, value: JsJson) {
    js! { document.documentElement.style.setProperty(name, value) };
}
