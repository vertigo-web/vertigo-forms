use vertigo::{DomNode, css, dom};
use vertigo_forms::{ScrollToTop, ScrollToTopParams};

pub fn scroll_to_top() -> DomNode {
    let lines = (1..=100).map(|number| dom! { <p>"Line " {number}</p> });

    // In the other corner, with a word on it, shown as soon as the page moves
    let custom = ScrollToTopParams {
        shown_from: 0.0,
        css: ScrollToTopParams::default().css
            + css! {"
                right: auto;
                left: 20px;
                width: auto;
                padding: 0 12px;
                border-radius: 6px;
                font-size: 16px;
            "},
        symbol: "Top".to_string(),
        label: "Back to the top".to_string(),
    };

    dom! {
        <div>
            <p>
                "Scroll down the page: the button in the bottom right corner shows once it's 200 px "
                "down, the one in the bottom left as soon as the page moves."
            </p>
            {..lines}
            <ScrollToTop params={} />
            <ScrollToTop params={custom} />
        </div>
    }
}
