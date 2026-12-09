//! Story "Suggest": a field of a fruit, with the last thing it did below, a field of several
//! fruits, each chosen one gone from the list, and a field the app takes away. The suggestions
//! come 100 ms after the field asks, as from a server.

use std::time::Duration;

use actix_web::rt::time::sleep;
use vertigo_forms_e2e::prelude::*;

const FRUIT: &str = "//input[@title='Fruit']";
const SEVERAL: &str = "//input[@title='Several fruits']";
const TAKEN: &str = "//input[@title='Taken away']";
const LAST: &str = "//p[starts-with(normalize-space(.), 'Last:')]";
const CHOSEN: &str = "//p[starts-with(normalize-space(.), 'Chosen:')]";
const ASKED: &str = "//p[starts-with(normalize-space(.), 'Asked:')]";

/// Longer than anything the page does after an event: the field taken away asks 500 ms after
/// the last key.
const SETTLE: Duration = Duration::from_millis(1000);

/// The list under `field`.
fn list(field: &str) -> String {
    format!("{field}/following-sibling::ul[@role='listbox']")
}

/// The suggestions under `field`.
fn items(field: &str) -> String {
    format!("{}/li", list(field))
}

/// The highlighted suggestion under `field`.
fn highlighted(field: &str) -> String {
    format!("{}[@aria-selected='true']", items(field))
}

/// The element of the XPath `arguments[0]`, in a script.
const FIND: &str = "const find = (path) => document
    .evaluate(path, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null)
    .singleNodeValue;";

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

pub async fn enter_done_by_the_app_closes_the_list(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(SEVERAL)).await?;

    input.send_keys("kiwi").await?;
    wait_for_items(&ctx, SEVERAL, &["kiwi"]).await?;
    input.send_keys(Key::Enter).await?;

    ctx.wait_for_text_of(By::XPath(CHOSEN), "Chosen: kiwi")
        .await?;
    ctx.wait_for_value(By::XPath(SEVERAL), "").await?;
    // Not the list of the text before, from which kiwi would be chosen again
    wait_for_items(&ctx, SEVERAL, &[]).await
}

pub async fn a_new_answer_keeps_the_highlight_on_its_suggestion(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(FRUIT)).await?;

    input.send_keys("bl").await?;
    wait_for_items(&ctx, FRUIT, &["blackberry", "blueberry"]).await?;
    // Back to "b": the list of "bl" stays till the answer comes, the arrows highlight on it
    input
        .send_keys(Key::Backspace + Key::Down + Key::Down)
        .await?;
    wait_for_items(&ctx, FRUIT, &["banana", "blackberry", "blueberry"]).await?;

    let shown = ctx.text_of(By::XPath(highlighted(FRUIT))).await?;
    ensure!(
        shown == "blueberry",
        "{shown:?} highlighted by the answer, not blueberry"
    );
    input.send_keys(Key::Enter).await?;
    ctx.wait_for_text_of(By::XPath(LAST), "Last: Picked: blueberry")
        .await
}

pub async fn a_press_on_the_list_keeps_the_focus_in_the_field(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(FRUIT)).await?;

    input.send_keys("a").await?;
    wait_for_items(&ctx, FRUIT, &["apple", "apricot", "avocado"]).await?;

    // On the list itself, f. ex. its scrollbar, with no item under the pointer
    let kept = ctx
        .js_with(
            &format!(
                "{FIND}
                 const press = new MouseEvent('mousedown', {{ bubbles: true, cancelable: true }});
                 find(arguments[0]).dispatchEvent(press);
                 return press.defaultPrevented;"
            ),
            vec![json!(list(FRUIT))],
        )
        .await?;
    ensure!(
        kept == json!(true),
        "a press on the list takes the focus from the field, which closes the list"
    );
    Ok(())
}

/// Whether the list under `arguments[0]` is the one marked before, which suggestion is
/// highlighted on it, and whether all of it is in the list's view.
const HIGHLIGHT_SHOWN: &str = "
    const list = find(arguments[0]);
    const item = list.querySelector(\"[aria-selected='true']\");
    if (item === null) {
        return null;
    }
    const view = list.getBoundingClientRect();
    const place = item.getBoundingClientRect();
    return {
        marked: list.marked === true,
        item: item.textContent,
        in_view: place.top >= view.top - 1 && place.bottom <= view.bottom + 1,
    };
";

async fn wait_for_highlight_shown(ctx: &Ctx, expected: &str) -> Result<()> {
    let expected = json!({ "marked": true, "item": expected, "in_view": true });
    let mut last = Value::Null;
    ctx.wait_for(&format!("{expected} highlighted"), async || {
        last = ctx
            .js_with(
                &format!("{FIND}{HIGHLIGHT_SHOWN}"),
                vec![json!(list(FRUIT))],
            )
            .await?;
        Ok((last == expected).then_some(()))
    })
    .await
    .with_context(|| format!("last: {last} (marked: false - the list was rendered anew)"))
}

pub async fn arrows_keep_the_highlighted_suggestion_in_view(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(FRUIT)).await?;

    input.send_keys("p").await?;
    ctx.wait_for("the fruits starting with p", async || {
        Ok((ctx.texts(By::XPath(items(FRUIT))).await?.len() == 13).then_some(()))
    })
    .await?;
    let scrolls = ctx
        .js_with(
            &format!(
                "{FIND}
                 const list = find(arguments[0]);
                 list.marked = true;
                 return list.scrollHeight > list.clientHeight;"
            ),
            vec![json!(list(FRUIT))],
        )
        .await?;
    ensure!(
        scrolls == json!(true),
        "the list shows all, nothing to scroll"
    );

    // From none to the last one, at the bottom, and around to the first, at the top
    input.send_keys(Key::Up).await?;
    wait_for_highlight_shown(&ctx, "prune").await?;
    input.send_keys(Key::Down).await?;
    wait_for_highlight_shown(&ctx, "papaya").await
}

/// A visitor types a fruit into "Several fruits" before the app starts. See
/// `submit::VISITOR` for when it runs.
const TYPED_BEFORE: &str = r#"
    document.addEventListener('DOMContentLoaded', () => {
        document.querySelector("input[name='fruits']").value = 'kiwi';
        window.visitorWasFirst = window.__vertigo_hydration === undefined;
    });
"#;

pub async fn text_typed_before_the_app_started_is_cleared_by_it(ctx: Ctx) -> Result<()> {
    ctx.cdp()
        .send_raw(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": TYPED_BEFORE }),
        )
        .await?;
    ctx.open("/suggest").await?;
    ensure!(
        ctx.js("return window.visitorWasFirst ?? null").await? == json!(true),
        "the visitor should have typed before the app started"
    );
    ctx.wait_for_value(By::XPath(SEVERAL), "kiwi").await?;

    // The comma adds the fruit, and the app sets the text to "", what it is to the app
    ctx.find(By::XPath(SEVERAL)).await?.send_keys(",").await?;
    ctx.wait_for_text_of(By::XPath(CHOSEN), "Chosen: kiwi")
        .await?;
    ctx.wait_for_value(By::XPath(SEVERAL), "").await
}

pub async fn only_the_main_button_picks(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(FRUIT)).await?;

    input.send_keys("a").await?;
    wait_for_items(&ctx, FRUIT, &["apple", "apricot", "avocado"]).await?;

    // The right button, f. ex. to copy the fruit: no click comes of it
    ctx.js_with(
        &format!(
            "{FIND}
             const item = find(arguments[0]);
             for (const type of ['mousedown', 'mouseup', 'contextmenu']) {{
                 item.dispatchEvent(
                     new MouseEvent(type, {{ bubbles: true, cancelable: true, button: 2 }}),
                 );
             }}"
        ),
        vec![json!(format!(
            "{}[normalize-space(.)='apricot']",
            items(FRUIT)
        ))],
    )
    .await?;
    sleep(SETTLE).await;

    let last = ctx.text_of(By::XPath(LAST)).await?;
    ensure!(!last.contains("Picked"), "the right button picks: {last:?}");
    wait_for_items(&ctx, FRUIT, &["apple", "apricot", "avocado"]).await
}

pub async fn the_server_renders_a_plain_field(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;

    // Parsed as the browser parses a page, but without running it
    let from_server = ctx
        .js_with(
            "return fetch(arguments[0])
                 .then(response => response.text())
                 .then(html => new DOMParser()
                     .parseFromString(html, 'text/html')
                     .querySelector(\"input[name='fruit']\")
                     .getAttributeNames());",
            vec![json!("/suggest")],
        )
        .await?;
    let names = from_server
        .as_array()
        .context("the attributes of the field")?
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    ensure!(
        names.contains(&"name")
            && !names
                .iter()
                .any(|name| ["role", "autocomplete"].contains(name) || name.starts_with("aria-")),
        "the field from the server isn't a plain one: {names:?}"
    );

    let input = ctx.find(By::XPath(FRUIT)).await?;
    ensure!(
        input.attr("role").await?.as_deref() == Some("combobox")
            && input.attr("autocomplete").await?.as_deref() == Some("off"),
        "the field isn't a combobox with the app running"
    );
    Ok(())
}

pub async fn a_field_taken_away_asks_nothing(ctx: Ctx) -> Result<()> {
    ctx.open("/suggest").await?;
    let input = ctx.find(By::XPath(TAKEN)).await?;

    input.send_keys("a").await?;
    ctx.wait_for_text_of(By::XPath(ASKED), "Asked: 1").await?;

    input.send_keys("p").await?;
    // As by the app, the field keeping the focus: a click of the mouse would leave it
    ctx.js_with(
        &format!(
            "{FIND}
             const field = find(arguments[0]);
             if (document.activeElement !== field) {{
                 throw new Error('the field has lost the focus');
             }}
             find(arguments[1]).click();"
        ),
        vec![
            json!(TAKEN),
            json!("//button[normalize-space(.)='Take the field away']"),
        ],
    )
    .await?;
    ctx.wait_for("the field gone", async || {
        Ok(ctx.texts(By::XPath(TAKEN)).await?.is_empty().then_some(()))
    })
    .await?;
    sleep(SETTLE).await;

    let asked = ctx.text_of(By::XPath(ASKED)).await?;
    ensure!(
        asked == "Asked: 1",
        "the field gone asked for \"ap\": {asked:?}"
    );
    Ok(())
}
