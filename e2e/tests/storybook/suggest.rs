//! Story "Suggest": a field of a fruit, with the last thing it did below, and a field of
//! several fruits, each chosen one gone from the list. The suggestions come 100 ms after the
//! field asks, as from a server.

use vertigo_forms_e2e::prelude::*;

const FRUIT: &str = "//input[@title='Fruit']";
const SEVERAL: &str = "//input[@title='Several fruits']";
const LAST: &str = "//p[starts-with(normalize-space(.), 'Last:')]";
const CHOSEN: &str = "//p[starts-with(normalize-space(.), 'Chosen:')]";

/// The suggestions under `field`.
fn items(field: &str) -> String {
    format!("{field}/following-sibling::ul[@role='listbox']/li")
}

async fn wait_for_items(ctx: &Ctx, field: &str, expected: &[&str]) -> Result<()> {
    let mut last = Vec::new();
    ctx.wait_for(&format!("suggestions {expected:?}"), async || {
        let shown = ctx.texts(By::XPath(items(field))).await?;
        let matches = shown == expected;
        last = shown;
        Ok(matches.then_some(()))
    })
    .await
    .with_context(|| format!("last suggestions: {last:?}"))
}

pub async fn typing_shows_suggestions_and_a_click_picks(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(FRUIT)).await?;
    ensure!(
        input.attr("aria-expanded").await?.as_deref() == Some("false"),
        "the list is open before typing"
    );

    input.send_keys("ap").await?;
    wait_for_items(&ctx, FRUIT, &["apple", "apricot"]).await?;
    ensure!(
        input.attr("aria-expanded").await?.as_deref() == Some("true"),
        "the field doesn't tell the list is open"
    );

    ctx.find(By::XPath(format!(
        "{}[normalize-space(.)='apricot']",
        items(FRUIT)
    )))
    .await?
    .click()
    .await?;
    ctx.wait_for_text_of(By::XPath(LAST), "Last: Picked: apricot")
        .await?;
    ctx.wait_for_value(By::XPath(FRUIT), "apricot").await?;
    wait_for_items(&ctx, FRUIT, &[]).await
}

pub async fn arrows_highlight_and_enter_picks(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(FRUIT)).await?;

    input.send_keys("b").await?;
    wait_for_items(&ctx, FRUIT, &["banana", "blackberry", "blueberry"]).await?;
    input.send_keys(Key::Down).await?;
    input.send_keys(Key::Down).await?;
    input.send_keys(Key::Down).await?;
    input.send_keys(Key::Up).await?;

    let active = input
        .attr("aria-activedescendant")
        .await?
        .unwrap_or_default();
    let highlighted = ctx
        .find(By::XPath(format!(
            "{}[@aria-selected='true']",
            items(FRUIT)
        )))
        .await?;
    ensure!(
        highlighted.attr("id").await?.as_deref() == Some(active.as_str()),
        "the field names {active:?}, not the highlighted suggestion"
    );
    ensure!(
        highlighted.text().await? == "blackberry",
        "the second one isn't highlighted"
    );

    input.send_keys(Key::Enter).await?;
    ctx.wait_for_text_of(By::XPath(LAST), "Last: Picked: blackberry")
        .await?;
    ctx.wait_for_value(By::XPath(FRUIT), "blackberry").await
}

pub async fn enter_without_a_highlight_goes_to_the_app(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(FRUIT)).await?;

    input.send_keys("kiwi").await?;
    wait_for_items(&ctx, FRUIT, &["kiwi"]).await?;
    input.send_keys(Key::Enter).await?;

    ctx.wait_for_text_of(By::XPath(LAST), "Last: Entered: kiwi")
        .await
}

pub async fn escape_and_leaving_close_the_list(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(FRUIT)).await?;

    input.send_keys("a").await?;
    wait_for_items(&ctx, FRUIT, &["apple", "apricot", "avocado"]).await?;
    input.send_keys(Key::Escape).await?;
    wait_for_items(&ctx, FRUIT, &[]).await?;

    input.send_keys("v").await?;
    wait_for_items(&ctx, FRUIT, &["avocado"]).await?;
    ctx.find(By::XPath("//h4[normalize-space(.)='Fruit']"))
        .await?
        .click()
        .await?;
    wait_for_items(&ctx, FRUIT, &[]).await?;
    ctx.wait_for_text_of(By::XPath(LAST), "Last: Left with: av")
        .await
}

pub async fn chosen_ones_are_gone_from_the_list(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(SEVERAL)).await?;

    input.send_keys("a").await?;
    wait_for_items(&ctx, SEVERAL, &["apple", "apricot", "avocado"]).await?;
    input.send_keys(Key::Down + Key::Enter).await?;
    ctx.wait_for_text_of(By::XPath(CHOSEN), "Chosen: apple")
        .await?;
    ctx.wait_for_value(By::XPath(SEVERAL), "").await?;

    input.send_keys("a").await?;
    wait_for_items(&ctx, SEVERAL, &["apricot", "avocado"]).await?;

    // typed whole, a comma adds it
    ctx.retype(&input, "banana,").await?;
    ctx.wait_for_text_of(By::XPath(CHOSEN), "Chosen: apple, banana")
        .await
}
