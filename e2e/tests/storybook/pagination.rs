//! Story "Pagination": the first, the 100th and the last of 4981 pages, page 2 of 57 without
//! numbers, and a single page. The links lead to `#page-N`.

use vertigo_forms_e2e::prelude::*;

/// What a pagination shows, link by link.
async fn items(ctx: &Ctx, class: &str) -> Result<Vec<String>> {
    ctx.texts(By::Css(format!("nav.{class} > *"))).await
}

pub async fn numbers_around_the_current_page(ctx: Ctx) -> Result<()> {
    ctx.open("/pagination").await?;

    let shown = items(&ctx, "middle").await?;
    ensure!(
        shown
            == [
                "‹ Previous",
                "1",
                "…",
                "98",
                "99",
                "100",
                "101",
                "102",
                "…",
                "4981",
                "Next ›"
            ],
        "page 100 shows {shown:?}"
    );

    let current = ctx
        .text_of(By::Css("nav.middle [aria-current='page']"))
        .await?;
    ensure!(current == "100", "the current page is {current:?}");

    let hrefs = ctx.hrefs("nav.middle a").await?;
    let hrefs: Vec<_> = hrefs
        .iter()
        .map(|href| href.rsplit('#').next().unwrap_or_default())
        .collect();
    ensure!(
        hrefs
            == [
                "page-99",
                "page-1",
                "page-98",
                "page-99",
                "page-101",
                "page-102",
                "page-4981",
                "page-101"
            ],
        "the links lead to {hrefs:?}"
    );

    let prev = ctx.find(By::Css("nav.middle a[rel='prev']")).await?;
    ensure!(
        prev.text().await? == "‹ Previous",
        "rel=prev is not on the previous page"
    );
    let next = ctx.find(By::Css("nav.middle a[rel='next']")).await?;
    ensure!(
        next.text().await? == "Next ›",
        "rel=next is not on the next page"
    );
    Ok(())
}

pub async fn first_and_last_page_without_a_way_further(ctx: Ctx) -> Result<()> {
    ctx.open("/pagination").await?;

    let first = items(&ctx, "first").await?;
    ensure!(
        first == ["1", "2", "3", "…", "4981", "Next ›"],
        "the first page shows {first:?}"
    );
    let last = items(&ctx, "last").await?;
    ensure!(
        last == ["‹ Previous", "1", "…", "4979", "4980", "4981"],
        "the last page shows {last:?}"
    );
    Ok(())
}

pub async fn position_without_numbers(ctx: Ctx) -> Result<()> {
    ctx.open("/pagination").await?;

    let shown = items(&ctx, "position").await?;
    ensure!(
        shown == ["‹ Previous", "Page 2 of 57", "Next ›"],
        "page 2 of 57 shows {shown:?}"
    );
    Ok(())
}

pub async fn a_single_page_shows_nothing(ctx: Ctx) -> Result<()> {
    ctx.open("/pagination").await?;
    ctx.wait_for_none(By::Css("nav.single")).await
}
