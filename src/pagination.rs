use std::rc::Rc;

use vertigo::{Css, DomComment, DomElement, DomNode, component, css, dom_element};

/// The address of a page of the list by its number, from 1, f. ex. `?page=2`. A closure
/// `|page: u64| ...` passed to [`Pagination`] turns into this, and so does an
/// `Rc<dyn Fn(u64) -> String>` the app already has.
#[derive(Clone)]
pub struct PageHref(Rc<dyn Fn(u64) -> String>);

impl<F: Fn(u64) -> String + 'static> From<F> for PageHref {
    fn from(href: F) -> Self {
        Self(Rc::new(href))
    }
}

impl From<Rc<dyn Fn(u64) -> String>> for PageHref {
    fn from(href: Rc<dyn Fn(u64) -> String>) -> Self {
        Self(href)
    }
}

/// What [`Pagination`] shows between the links to the previous page and the next.
#[derive(Clone)]
pub enum PageNumbers {
    /// The numbers of the first page, the last, and of this many on each side of the current
    /// one, with [`PaginationParams::gap`] for the pages left out between them - also for a list
    /// of thousands of pages. Always as many of them, so that the links stay in their places
    /// from page to page: near an end the numbers run up to it.
    Around(u64),
    /// No numbers, only where the reader is, f. ex. "Page 2 of 57", from the current page and
    /// the number of pages - see [`PageNumbers::position`].
    Position(Rc<dyn Fn(u64, u64) -> String>),
}

impl PageNumbers {
    /// Where the reader is, from the current page and the number of pages.
    ///
    /// ```
    /// use vertigo_forms::PageNumbers;
    ///
    /// let numbers = PageNumbers::position(|page, total| format!("Page {page} of {total}"));
    /// ```
    pub fn position(text: impl Fn(u64, u64) -> String + 'static) -> Self {
        Self::Position(Rc::new(text))
    }
}

/// What [`Pagination`] shows and how it looks.
#[derive(Clone)]
pub struct PaginationParams {
    /// Numbers of pages or where the reader is, see [`PageNumbers`].
    pub numbers: PageNumbers,
    /// The link to the previous page, with `rel="prev"`; on the first page in its place
    /// the same text not as a link, see [`PaginationParams::disabled_css`].
    pub previous: String,
    /// The link to the next page, with `rel="next"`; on the last page in its place the same
    /// text not as a link.
    pub next: String,
    /// Read out by screen readers for the `<nav>`.
    pub label: String,
    /// In place of the numbers left out, see [`PageNumbers::Around`]. Hidden from screen
    /// readers.
    pub gap: String,
    /// How the `<nav>` looks: by default the links in a row, centered.
    pub css: Css,
    /// A class of the `<nav>`, f. ex. for a stylesheet of the app.
    pub class: Option<String>,
    /// How each item looks - a link, the current page, the gap, the position and the previous
    /// or the next page missing - besides their own CSS below.
    pub item_css: Css,
    /// How the current page looks, a `<span aria-current="page">`.
    pub current_css: Css,
    /// A class of the current page, f. ex. for a stylesheet of the app.
    pub current_class: Option<String>,
    /// How the gap looks.
    pub gap_css: Css,
    /// A class of the gap.
    pub gap_class: Option<String>,
    /// How where the reader is looks, see [`PageNumbers::Position`].
    pub position_css: Css,
    /// A class of where the reader is.
    pub position_class: Option<String>,
    /// How the previous or the next page missing looks, its text in place of the link, so that
    /// the other links don't move. Hidden from screen readers.
    pub disabled_css: Css,
    /// A class of the previous or the next page missing.
    pub disabled_class: Option<String>,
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
            position_css: css! {"
                border-color: transparent;
            "},
            position_class: None,
            disabled_css: css! {"
                color: #aaa;
                border-color: #eee;
            "},
            disabled_class: None,
        }
    }
}

impl PaginationParams {
    /// For links styled by a stylesheet of the app, with none of the CSS here: the `<nav>` has
    /// the class `class`, and its parts the classes made of it - `{class}-current`,
    /// `{class}-gap`, `{class}-position` and `{class}-disabled`.
    ///
    /// ```
    /// use vertigo_forms::PaginationParams;
    ///
    /// let params = PaginationParams {
    ///     previous: "« Newer".to_string(),
    ///     next: "Older »".to_string(),
    ///     ..PaginationParams::for_stylesheet("pages")
    /// };
    /// assert_eq!(params.gap_class.as_deref(), Some("pages-gap"));
    /// ```
    pub fn for_stylesheet(class: impl Into<String>) -> Self {
        let class = class.into();
        let part = |name: &str| Some(format!("{class}-{name}"));
        Self {
            css: Css::default(),
            item_css: Css::default(),
            current_css: Css::default(),
            current_class: part("current"),
            gap_css: Css::default(),
            gap_class: part("gap"),
            position_css: Css::default(),
            position_class: part("position"),
            disabled_css: Css::default(),
            disabled_class: part("disabled"),
            class: Some(class),
            ..Self::default()
        }
    }
}

/// Links to the pages of a long list, f. ex. under search results: to the previous page, to
/// the next, and between them numbers of pages or where the reader is, as
/// [`PaginationParams::numbers`] say. They are plain links, so they work without JavaScript,
/// and the previous and the next page have `rel="prev"` and `rel="next"`.
///
/// With a single page, or none, there is nothing to show. A page past the last one, f. ex.
/// of a list grown shorter, isn't any of the pages: the previous page is then the last one.
///
/// It shows the page it's given, so in an app, whose links change the address without loading
/// the page anew, it goes in a `render_value` of the page from the address:
///
/// ```
/// use vertigo::{Value, dom};
/// use vertigo_forms::{PageNumbers, Pagination, PaginationParams};
///
/// // f. ex. from the address, `?page=7`
/// let page = Value::new(7_u64);
/// let total_pages: u64 = 120;
/// let href = |page: u64| format!("?page={page}");
///
/// let numbers = page.to_computed().render_value(move |page| {
///     dom! { <Pagination page={page} total_pages={total_pages} href={href} params={} /> }
/// });
///
/// let position = PaginationParams {
///     numbers: PageNumbers::position(|page, total| format!("Page {page} of {total}")),
///     ..Default::default()
/// };
/// let position = page.to_computed().render_value(move |page| {
///     let params = position.clone();
///     dom! { <Pagination page={page} total_pages={total_pages} href={href} params={params} /> }
/// });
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
    // Past the last page, or before the first, none of them is the current one
    let current = (1..=total_pages).contains(&page).then_some(page);
    let previous = match page {
        0 | 1 => None,
        page => Some(page.min(total_pages.saturating_add(1)) - 1),
    };
    let next = (page < total_pages).then(|| page + 1);
    let PageHref(href) = href;

    let link = |number: u64, text: String| {
        let href = href(number);
        look(
            dom_element! { <a href={href}>{text}</a> },
            params.item_css.clone(),
            &None,
        )
    };
    let missing = |text: &str| {
        look(
            dom_element! { <span aria-hidden="true">{text}</span> },
            params.item_css.clone() + params.disabled_css.clone(),
            &params.disabled_class,
        )
    };
    // Children added one by one, with no lists of them, which would each cost the app code of
    // their own
    let nav = look(
        dom_element! { <nav aria-label={&params.label} /> },
        params.css.clone(),
        &params.class,
    );
    nav.add_child(match previous {
        Some(previous) => link(previous, params.previous.clone()).attr("rel", "prev"),
        None => missing(&params.previous),
    });
    match &params.numbers {
        PageNumbers::Around(around) => {
            let anchor = page.clamp(1, total_pages);
            for number in visible_pages(anchor, total_pages, *around) {
                nav.add_child(match number {
                    Some(number) if Some(number) == current => look(
                        dom_element! { <span aria-current="page">{number}</span> },
                        params.item_css.clone() + params.current_css.clone(),
                        &params.current_class,
                    ),
                    Some(number) => link(number, number.to_string()),
                    None => look(
                        dom_element! { <span aria-hidden="true">{&params.gap}</span> },
                        params.item_css.clone() + params.gap_css.clone(),
                        &params.gap_class,
                    ),
                });
            }
        }
        PageNumbers::Position(position) => {
            let text = position(page, total_pages);
            nav.add_child(look(
                dom_element! { <span>{text}</span> },
                params.item_css.clone() + params.position_css.clone(),
                &params.position_class,
            ));
        }
    }
    nav.add_child(match next {
        Some(next) => link(next, params.next.clone()).attr("rel", "next"),
        None => missing(&params.next),
    });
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

/// The numbers [`PageNumbers::Around`] shows around `page`, `None` for a gap. Always as many:
/// the first page, a gap, the pages around, a gap and the last - near an end the pages run up
/// to it, with no gap there. A gap stands for two pages at least, as a page alone has the room
/// for its number.
fn visible_pages(page: u64, total_pages: u64, around: u64) -> Vec<Option<u64>> {
    let slots = around.saturating_mul(2).saturating_add(5);
    if total_pages <= slots {
        return (1..=total_pages).map(Some).collect();
    }
    let (from, to) = if page <= around.saturating_add(3) {
        (1, slots - 2)
    } else if page >= total_pages.saturating_sub(around).saturating_sub(2) {
        (total_pages - (slots - 3), total_pages)
    } else {
        (page - around, page + around)
    };

    let mut pages = Vec::new();
    if from > 1 {
        pages.extend([Some(1), None]);
    }
    pages.extend((from..=to).map(Some));
    if to < total_pages {
        pages.extend([None, Some(total_pages)]);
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

    use super::{PageHref, PageNumbers, Pagination, PaginationParams, visible_pages};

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
            render(6, 12, PaginationParams::for_stylesheet("pages")),
            "<nav aria-label='Pages' class='pages'>\
                <a href='?page=5' rel='prev'>‹ Previous</a>\
                <a href='?page=1'>1</a>\
                <span aria-hidden='true' class='pages-gap'>…</span>\
                <a href='?page=4'>4</a>\
                <a href='?page=5'>5</a>\
                <span aria-current='page' class='pages-current'>6</span>\
                <a href='?page=7'>7</a>\
                <a href='?page=8'>8</a>\
                <span aria-hidden='true' class='pages-gap'>…</span>\
                <a href='?page=12'>12</a>\
                <a href='?page=7' rel='next'>Next ›</a>\
            </nav>"
        );
    }

    #[test]
    fn the_position_between_the_previous_and_the_next() {
        let params = PaginationParams {
            numbers: PageNumbers::position(|page, total| format!("Page {page} of {total}")),
            ..PaginationParams::for_stylesheet("pages")
        };
        assert_eq!(
            render(1, 57, params),
            "<nav aria-label='Pages' class='pages'>\
                <span aria-hidden='true' class='pages-disabled'>‹ Previous</span>\
                <span class='pages-position'>Page 1 of 57</span>\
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
    fn a_page_past_the_last_leads_back_to_it() {
        assert_eq!(
            render(12, 3, PaginationParams::for_stylesheet("pages")),
            "<nav aria-label='Pages' class='pages'>\
                <a href='?page=3' rel='prev'>‹ Previous</a>\
                <a href='?page=1'>1</a>\
                <a href='?page=2'>2</a>\
                <a href='?page=3'>3</a>\
                <span aria-hidden='true' class='pages-disabled'>Next ›</span>\
            </nav>"
        );
    }

    #[test]
    fn a_page_before_the_first_leads_to_it() {
        assert_eq!(
            render(0, 3, PaginationParams::for_stylesheet("pages")),
            "<nav aria-label='Pages' class='pages'>\
                <span aria-hidden='true' class='pages-disabled'>‹ Previous</span>\
                <a href='?page=1'>1</a>\
                <a href='?page=2'>2</a>\
                <a href='?page=3'>3</a>\
                <a href='?page=1' rel='next'>Next ›</a>\
            </nav>"
        );
    }

    #[test]
    fn an_address_shared_by_the_app() {
        let shared: Rc<dyn Fn(u64) -> String> = Rc::new(|page| format!("/list/{page}"));
        let PageHref(href) = PageHref::from(shared.clone());
        assert_eq!(href(3), "/list/3");
        assert!(Rc::ptr_eq(&href, &shared));
    }

    #[test]
    fn at_the_start() {
        assert_eq!(
            visible_pages(1, 4981, 2),
            vec![
                Some(1),
                Some(2),
                Some(3),
                Some(4),
                Some(5),
                Some(6),
                Some(7),
                None,
                Some(4981)
            ]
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
            vec![
                Some(1),
                None,
                Some(4975),
                Some(4976),
                Some(4977),
                Some(4978),
                Some(4979),
                Some(4980),
                Some(4981)
            ]
        );
    }

    #[test]
    fn always_as_many_with_the_page_and_gaps_of_two_pages_at_least() {
        for around in 0..4 {
            for total_pages in [around * 2 + 6, around * 2 + 7, 50] {
                for page in 1..=total_pages {
                    let pages = visible_pages(page, total_pages, around);
                    let shown = format!("page {page} of {total_pages}, {around} around: {pages:?}");
                    assert_eq!(pages.len() as u64, around * 2 + 5, "{shown}");
                    assert_eq!(pages.first(), Some(&Some(1)), "{shown}");
                    assert_eq!(pages.last(), Some(&Some(total_pages)), "{shown}");
                    assert!(pages.contains(&Some(page)), "{shown}");
                    for window in pages.windows(3) {
                        if let [Some(before), None, Some(after)] = window {
                            assert!(after - before > 2, "{shown}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_page_alone_has_its_number() {
        assert_eq!(
            visible_pages(5, 9, 2),
            (1..=9).map(Some).collect::<Vec<_>>()
        );
        assert_eq!(
            visible_pages(4, 4, 1),
            vec![Some(1), Some(2), Some(3), Some(4)]
        );
    }

    #[test]
    fn a_few_pages_without_gaps() {
        assert_eq!(visible_pages(2, 3, 2), vec![Some(1), Some(2), Some(3)]);
        assert_eq!(visible_pages(1, 1, 2), vec![Some(1)]);
        assert_eq!(
            visible_pages(3, 5, 0),
            vec![Some(1), Some(2), Some(3), Some(4), Some(5)]
        );
    }
}
