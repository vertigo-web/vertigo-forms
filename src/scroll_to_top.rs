use vertigo::{AttrGroup, Css, JsJson, ScrollEvent, Value, bind, component, css, dom, js};

/// What [`ScrollToTop`] looks like, and from where it shows.
#[derive(Clone)]
pub struct ScrollToTopParams {
    /// How far down the page has to be scrolled for the button to show, in CSS pixels.
    pub shown_from: f64,
    /// How the button looks and where it is: by default a round one in the bottom right corner
    /// of the window, under a [`Modal`](crate::Modal). It has `position: fixed`, and the
    /// component shows and hides it with `opacity` and `visibility`, which a `transition` here
    /// may soften.
    pub css: Css,
    /// What the button shows.
    pub symbol: String,
    /// Title of the button, shown on hover and read out by screen readers.
    pub label: String,
}

impl Default for ScrollToTopParams {
    fn default() -> Self {
        Self {
            shown_from: 200.0,
            css: css! {"
                right: 20px;
                bottom: 20px;
                z-index: 900;
                width: 48px;
                height: 48px;
                padding: 0;
                border: none;
                border-radius: 50%;
                background-color: rgba(0, 0, 0, 0.6);
                box-shadow: 0 2px 6px rgba(0, 0, 0, 0.3);
                color: white;
                font-size: 24px;
                line-height: 1;
                cursor: pointer;
                transition: opacity 0.3s, visibility 0.3s, background-color 0.2s;

                :hover {
                    background-color: rgba(0, 0, 0, 0.8);
                };
            "},
            symbol: "↑".to_string(),
            label: "Scroll to top".to_string(),
        }
    }
}

/// A button in the corner of the window that scrolls the page back to the top, shown once the
/// page is scrolled down by [`ScrollToTopParams::shown_from`] - also when the page is there
/// already as the app starts, f. ex. after a reload. The page goes up smoothly, or at once for
/// those who asked their system for less motion.
///
/// Hidden, the button is out of the way of clicks, the keyboard and screen readers. The server
/// renders it hidden.
///
/// Attributes of `b` go to the button, f. ex. `b:data-testid="to-top"`.
///
/// The button has `position: fixed`, so no ancestor of the component may have a `transform` or
/// a `filter`, which would make it fixed to that ancestor instead of the window.
///
/// Example:
/// ```
/// use vertigo::dom;
/// use vertigo_forms::ScrollToTop;
///
/// dom! {
///     <div>
///         <p>"A long read"</p>
///         <ScrollToTop params={} />
///     </div>
/// };
/// ```
#[component]
pub fn ScrollToTop(
    params: ScrollToTopParams,
    /// Additional attributes for the button
    b: AttrGroup,
) {
    let shown = Value::new(false);
    let shown_from = params.shown_from;
    let on_scroll = bind!(shown, |page: ScrollEvent| {
        shown.set(page.scroll_top > shown_from)
    });

    let look = params.css.clone();
    let css = shown.map(move |shown| {
        let (opacity, visibility) = if shown {
            ("1", "visible")
        } else {
            ("0", "hidden")
        };

        let fixed = css! {"position: fixed;"} + look.clone();

        // After the look, so that it can't keep a hidden button visible
        fixed
            + css! {"
                opacity: {opacity};
                visibility: {visibility};
            "}
    });

    dom! {
        <button
            {css}
            type="button"
            title={&params.label}
            aria-label={&params.label}
            hook_scroll={on_scroll}
            on_click={|_| scroll_to_top()}
            {..b}
        >
            {&params.symbol}
        </button>
    }
}

/// To the top, smoothly, or at once for those who asked their system for less motion.
fn scroll_to_top() {
    let less_motion =
        js! { window.matchMedia("(prefers-reduced-motion: reduce)").matches } == JsJson::True;
    let behavior = if less_motion { "auto" } else { "smooth" };
    js! { window.scrollTo(vec![("top", 0.into()), ("behavior", behavior.into())]) };
}
