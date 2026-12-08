use std::rc::Rc;

use vertigo::{Css, DomComment, DomElement, DomNode, component, css, dom_element};

/// The address of a page of the list by its number, from 1, f. ex. `?page=2`. A closure
/// `|page: u64| ...` passed to [`Pagination`] turns into this.
#[derive(Clone)]
pub struct PageHref(Rc<dyn Fn(u64) -> String>);

impl<F: Fn(u64) -> String + 'static> From<F> for PageHref {
    fn from(href: F) -> Self {
        Self(Rc::new(href))
    }
}

/// What [`Pagination`] shows between the links to the previous page and the next.
#[derive(Clone)]
pub enum PageNumbers {
    /// The numbers of the first page, the last, and of this many on each side of the current
    /// one, with [`PaginationParams::gap`] for the pages left out between them - also for a list
    /// of thousands of pages.
    Around(u64),
    /// No numbers, only where the reader is, f. ex. "Page 2 of 57", from the current page and
    /// the number of pages.
    Position(Rc<dyn Fn(u64, u64) -> String>),
}

/// What [`Pagination`] shows and how it looks.
#[derive(Clone)]
pub struct PaginationParams {
    /// Numbers of pages or where the reader is, see [`PageNumbers`].
    pub numbers: PageNumbers,
    /// The link to the previous page, with `rel="prev"`, missing on the first page.
    pub previous: String,
    /// The link to the next page, with `rel="next"`, missing on the last page.
    pub next: String,
    /// Read out by screen readers for the `<nav>`.
    pub label: String,
    /// In place of the numbers left out, see [`PageNumbers::Around`].
    pub gap: String,
    /// How the `<nav>` looks: by default the links in a row, centered.
    pub css: Css,
    /// A class of the `<nav>`, f. ex. for a stylesheet of the app.
    pub class: Option<String>,
    /// How a link, the current page and the gap look, besides their own CSS below.
    pub item_css: Css,
    /// How the current page looks, a `<span aria-current="page">`.
    pub current_css: Css,
    /// A class of the current page, f. ex. for a stylesheet of the app.
    pub current_class: Option<String>,
    /// How the gap looks.
    pub gap_css: Css,
    /// A class of the gap.
    pub gap_class: Option<String>,
}

impl Default for PaginationParams {
    fn default() -> Self {
        Self {
            numbers: PageNumbers::Around(2),
            previous: "‹ Previous".to_string(),
            next: "Next ›".to_string(),
            label: "Pages".to_string(),
            gap: "…".to_string(),
            css: css! {"
                display: flex;
                flex-wrap: wrap;
                justify-content: center;
                gap: 4px;
            "},
            class: None,
            item_css: css! {"
                min-width: 2em;
                padding: 2px 6px;
                border: 1px solid #ccc;
                text-align: center;
            "},
            current_css: css! {"
                border-color: #555;
                font-weight: bold;
            "},
            current_class: None,
            gap_css: css! {"
                border-color: transparent;
            "},
            gap_class: None,
        }
    }
}

impl PaginationParams {
    /// For links styled by a stylesheet of the app, with none of the CSS here: the `<nav>`,
    /// the current page and the gap by their classes.
    ///
    /// ```
    /// use vertigo_forms::PaginationParams;
    ///
    /// let params = PaginationParams {
    ///     previous: "« Newer".to_string(),
    ///     next: "Older »".to_string(),
    ///     ..PaginationParams::for_stylesheet("pages", "page-current", "page-gap")
    /// };
    /// ```
    pub fn for_stylesheet(
        class: impl Into<String>,
        current_class: impl Into<String>,
        gap_class: impl Into<String>,
    ) -> Self {
        Self {
            css: Css::default(),
            class: Some(class.into()),
            item_css: Css::default(),
            current_css: Css::default(),
            current_class: Some(current_class.into()),
            gap_css: Css::default(),
            gap_class: Some(gap_class.into()),
            ..Self::default()
        }
    }
}

/// Links to the pages of a long list, f. ex. under search results: to the previous page, to
/// the next, and between them numbers of pages or where the reader is, as
/// [`PaginationParams::numbers`] say. They are plain links, so they work without JavaScript,
/// and the previous and the next page have `rel="prev"` and `rel="next"`.
///
/// With a single page, or none, there is nothing to show.
///
/// ```
/// use vertigo::dom;
/// use vertigo_forms::{PageNumbers, Pagination, PaginationParams};
///
/// let page: u64 = 7;
/// let total_pages: u64 = 120;
/// let href = |page: u64| format!("?page={page}");
///
/// let numbers = dom! {
///     <Pagination page={page} total_pages={total_pages} href={href} params={} />
/// };
///
/// let position = PaginationParams {
///     numbers: PageNumbers::Position(std::rc::Rc::new(|page, total| {
///         format!("Page {page} of {total}")
///     })),
///     ..Default::default()
/// };
/// let position = dom! {
///     <Pagination page={page} total_pages={total_pages} href={href} params={position} />
/// };
/// ```
#[component]
pub fn Pagination(
    /// The current page, from 1
    page: u64,
    total_pages: u64,
    href: PageHref,
    params: PaginationParams,
) {
    if total_pages <= 1 {
        return DomComment::new("pagination").into();
    }
    let page = page.clamp(1, total_pages);
    let PageHref(href) = href;

    let link = |number: u64, text: String| {
        let href = href(number);
        look(
            dom_element! { <a href={href}>{text}</a> },
            params.item_css.clone(),
            &None,
        )
    };
    // Children added one by one, with no lists of them, which would each cost the app code of
    // their own
    let nav = look(
        dom_element! { <nav aria-label={&params.label} /> },
        params.css.clone(),
        &params.class,
    );
    if page > 1 {
        nav.add_child(link(page - 1, params.previous.clone()).attr("rel", "prev"));
    }
    match &params.numbers {
        PageNumbers::Around(around) => {
            for number in visible_pages(page, total_pages, *around) {
                nav.add_child(match number {
                    Some(number) if number == page => look(
                        dom_element! { <span aria-current="page">{number}</span> },
                        params.item_css.clone() + params.current_css.clone(),
                        &params.current_class,
                    ),
                    Some(number) => link(number, number.to_string()),
                    None => look(
                        dom_element! { <span>{&params.gap}</span> },
                        params.item_css.clone() + params.gap_css.clone(),
                        &params.gap_class,
                    ),
                });
            }
        }
        PageNumbers::Position(position) => {
            let text = position(page, total_pages);
            nav.add_child(dom_element! { <span>{text}</span> });
        }
    }
    if page < total_pages {
        nav.add_child(link(page + 1, params.next.clone()).attr("rel", "next"));
    }
    DomNode::from(nav)
}

/// The CSS and the class of an element, each only if there is one - so that links styled by
/// a stylesheet have no empty `class`.
fn look(element: DomElement, css: Css, class: &Option<String>) -> DomElement {
    let element = match css.groups.is_empty() {
        true => element,
        false => element.css(css),
    };
    match class {
        Some(class) => element.attr("class", class.clone()),
        None => element,
    }
}

/// The numbers [`PageNumbers::Around`] shows, `None` for a gap. A gap stands for at least one
/// page, the first and the last page are always there.
fn visible_pages(page: u64, total_pages: u64, around: u64) -> Vec<Option<u64>> {
    let from = page.saturating_sub(around).max(1);
    let to = page.saturating_add(around).min(total_pages);

    let mut pages = Vec::new();
    if from > 1 {
        pages.push(Some(1));
        if from > 2 {
            pages.push(None);
        }
    }
    for number in from..=to {
        pages.push(Some(number));
    }
    if to < total_pages {
        if to < total_pages - 1 {
            pages.push(None);
        }
        pages.push(Some(total_pages));
    }
    pages
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use vertigo::{
        dev::inspect::{DomDebugFragment, log_start},
        dom,
    };

    use super::{PageNumbers, Pagination, PaginationParams, visible_pages};

    fn render(page: u64, total_pages: u64, params: PaginationParams) -> String {
        log_start();
        let href = |page: u64| format!("?page={page}");
        let _pagination = dom! {
            <Pagination page={page} total_pages={total_pages} href={href} params={params} />
        };
        // Without the debug attributes of the component
        DomDebugFragment::from_log()
            .to_pseudo_html()
            .replace(" v-component='Pagination'", "")
    }

    #[test]
    fn links_around_the_current_page() {
        assert_eq!(
            render(
                5,
                9,
                PaginationParams::for_stylesheet("pages", "current", "gap")
            ),
            "<nav aria-label='Pages' class='pages'>\
                <a href='?page=4' rel='prev'>‹ Previous</a>\
                <a href='?page=1'>1</a>\
                <span class='gap'>…</span>\
                <a href='?page=3'>3</a>\
                <a href='?page=4'>4</a>\
                <span aria-current='page' class='current'>5</span>\
                <a href='?page=6'>6</a>\
                <a href='?page=7'>7</a>\
                <span class='gap'>…</span>\
                <a href='?page=9'>9</a>\
                <a href='?page=6' rel='next'>Next ›</a>\
            </nav>"
        );
    }

    #[test]
    fn the_position_between_the_previous_and_the_next() {
        let params = PaginationParams {
            numbers: PageNumbers::Position(Rc::new(|page, total| {
                format!("Page {page} of {total}")
            })),
            ..PaginationParams::for_stylesheet("pages", "current", "gap")
        };
        assert_eq!(
            render(1, 57, params),
            "<nav aria-label='Pages' class='pages'>\
                <span>Page 1 of 57</span>\
                <a href='?page=2' rel='next'>Next ›</a>\
            </nav>"
        );
    }

    #[test]
    fn a_single_page_shows_nothing() {
        assert_eq!(
            render(1, 1, PaginationParams::default()),
            "<!-- pagination -->"
        );
        assert_eq!(
            render(1, 0, PaginationParams::default()),
            "<!-- pagination -->"
        );
    }

    #[test]
    fn a_page_past_the_last_is_the_last() {
        let html = render(
            12,
            3,
            PaginationParams::for_stylesheet("pages", "current", "gap"),
        );
        assert!(
            html.contains("<span aria-current='page' class='current'>3</span>"),
            "{html}"
        );
        assert!(!html.contains("rel='next'"), "{html}");
    }

    #[test]
    fn at_the_start() {
        assert_eq!(
            visible_pages(1, 4981, 2),
            vec![Some(1), Some(2), Some(3), None, Some(4981)]
        );
    }

    #[test]
    fn in_the_middle() {
        assert_eq!(
            visible_pages(100, 4981, 2),
            vec![
                Some(1),
                None,
                Some(98),
                Some(99),
                Some(100),
                Some(101),
                Some(102),
                None,
                Some(4981)
            ]
        );
    }

    #[test]
    fn at_the_end() {
        assert_eq!(
            visible_pages(4981, 4981, 2),
            vec![Some(1), None, Some(4979), Some(4980), Some(4981)]
        );
    }

    #[test]
    fn a_gap_of_one_page_is_a_gap_too() {
        assert_eq!(
            visible_pages(4, 4, 1),
            vec![Some(1), None, Some(3), Some(4)]
        );
        assert_eq!(
            visible_pages(3, 4, 1),
            vec![Some(1), Some(2), Some(3), Some(4)]
        );
    }

    #[test]
    fn a_few_pages_without_gaps() {
        assert_eq!(visible_pages(2, 3, 2), vec![Some(1), Some(2), Some(3)]);
        assert_eq!(visible_pages(1, 1, 2), vec![Some(1)]);
        assert_eq!(
            visible_pages(3, 5, 0),
            vec![Some(1), None, Some(3), None, Some(5)]
        );
    }
}
