use vertigo::{DomNode, dom};
use vertigo_forms::{PageNumbers, Pagination, PaginationParams};

/// The default look, with a class for the tests to find it by.
fn named(class: &str) -> PaginationParams {
    PaginationParams {
        class: Some(class.to_string()),
        ..Default::default()
    }
}

pub fn pagination() -> DomNode {
    let href = |page: u64| format!("#page-{page}");
    let (first, middle, last): (u64, u64, u64) = (1, 100, 4981);
    let (second, of_57, single): (u64, u64, u64) = (2, 57, 1);
    let (past, of_3): (u64, u64) = (12, 3);

    let position = PaginationParams {
        numbers: PageNumbers::position(|page, total| format!("Page {page} of {total}")),
        ..named("position")
    };

    dom! {
        <div>
            <p>"The first of 4981 pages:"</p>
            <Pagination page={first} total_pages={last} href={href} params={named("first")} />
            <p>"Page 100, with two pages on each side:"</p>
            <Pagination page={middle} total_pages={last} href={href} params={named("middle")} />
            <p>"The last page:"</p>
            <Pagination page={last} total_pages={last} href={href} params={named("last")} />
            <p>"Page 2 of 57, without numbers:"</p>
            <Pagination page={second} total_pages={of_57} href={href} params={position} />
            <p>"A single page, with nothing to show:"</p>
            <Pagination page={single} total_pages={single} href={href} params={named("single")} />
            <p>"Page 12 of a list grown shorter, of 3 pages:"</p>
            <Pagination page={past} total_pages={of_3} href={href} params={named("past")} />
        </div>
    }
}
