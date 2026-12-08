//! Story "Submit": a plain form - a text, a checkbox, `DateTimeInputs` and `Checks` of three
//! people - which the app sends, and a form posted where nothing answers. The storybook's
//! server answers the first one, after half a second, with an address carrying the fields it
//! got (`vertigo_forms_e2e::server`).

use vertigo_forms_e2e::prelude::*;

const FORM: &str = "form[action='/story/submit']";
const ANSWER: &str = "//p[starts-with(normalize-space(.), 'The server answered:')]";
const ANSWERS: &str = "//p[starts-with(normalize-space(.), 'Answers:')]";
const FAILURE: &str = "Not sent, try again";

/// The fields as the story renders them, in the address the server answers with.
const INITIAL_FIELDS: &str = "text=Hello&to=1&urgent=false&when=2026-12-24T18%3A30";

fn field(name: &str) -> By {
    By::Css(format!("{FORM} input[name='{name}']"))
}

fn person(name: &str) -> By {
    By::XPath(format!(
        "//label[normalize-space(.)={}]/input",
        xpath_literal(name)
    ))
}

fn date_or_time(kind: &str) -> By {
    By::Css(format!("{FORM} input[type='{kind}']"))
}

async fn set_value(ctx: &Ctx, by: By, value: &str) -> Result<()> {
    let field = ctx.find(by).await?;
    ctx.js_with(
        "arguments[0].value = arguments[1]",
        vec![field.to_json()?, json!(value)],
    )
    .await?;
    Ok(())
}

async fn wait_for_answer(ctx: &Ctx, fields: &str) -> Result<()> {
    ctx.wait_for_text_of(
        By::XPath(ANSWER),
        &format!("The server answered: /submit?{fields}"),
    )
    .await
}

pub async fn fields_go_as_json_and_the_page_stays(ctx: Ctx) -> Result<()> {
    ctx.open("/submit").await?;
    ctx.mark_document().await?;

    ctx.retype(&ctx.find(field("text")).await?, "Ala ma kota")
        .await?;
    ctx.find(field("urgent")).await?.click().await?;
    set_value(&ctx, date_or_time("date"), "2027-01-02").await?;
    set_value(&ctx, date_or_time("time"), "07:15").await?;
    ctx.find(person("Cid")).await?.click().await?;
    ctx.click_button("Send").await?;

    wait_for_answer(
        &ctx,
        "text=Ala+ma+kota&to=1&to=3&urgent=true&when=2027-01-02T07%3A15",
    )
    .await?;
    ctx.wait_for_text_of(By::XPath(ANSWERS), "Answers: 1")
        .await?;
    ctx.assert_same_document().await
}

pub async fn button_is_disabled_while_sending(ctx: Ctx) -> Result<()> {
    ctx.open("/submit").await?;

    ctx.click_button("Send").await?;
    ctx.wait_for("the button to be disabled", async || {
        Ok((!ctx.button("Send").await?.is_enabled().await?).then_some(()))
    })
    .await?;

    wait_for_answer(&ctx, INITIAL_FIELDS).await?;
    ensure!(
        ctx.button("Send").await?.is_enabled().await?,
        "the button stays disabled after the answer"
    );
    Ok(())
}

/// A second submit while the first one waits for the answer, f. ex. Enter pressed twice.
pub async fn second_submit_while_sending_is_ignored(ctx: Ctx) -> Result<()> {
    ctx.open("/submit").await?;

    ctx.js(&format!(
        "const form = document.querySelector(\"{FORM}\");
         form.requestSubmit();
         form.requestSubmit();"
    ))
    .await?;
    ctx.wait_for_text_of(By::XPath(ANSWERS), "Answers: 1")
        .await?;

    // Answered together with the first, a second one would be counted by now
    ctx.click_button("Send").await?;
    ctx.wait_for_text_of(By::XPath(ANSWERS), "Answers: 2").await
}

pub async fn date_without_time_goes_with_midnight(ctx: Ctx) -> Result<()> {
    ctx.open("/submit").await?;

    set_value(&ctx, date_or_time("time"), "").await?;
    ctx.click_button("Send").await?;
    wait_for_answer(&ctx, "text=Hello&to=1&urgent=false&when=2026-12-24T00%3A00").await?;

    set_value(&ctx, date_or_time("date"), "").await?;
    ctx.click_button("Send").await?;
    wait_for_answer(&ctx, "text=Hello&to=1&urgent=false&when=").await
}

pub async fn select_all_checks_all_and_then_none(ctx: Ctx) -> Result<()> {
    ctx.open("/submit").await?;
    let people = ["Ann", "Bob", "Cid"];

    ctx.click_button("Select all").await?;
    for name in people {
        ensure!(
            ctx.find(person(name)).await?.is_selected().await?,
            "{name} isn't checked after the first click"
        );
    }

    ctx.click_button("Select all").await?;
    for name in people {
        ensure!(
            !ctx.find(person(name)).await?.is_selected().await?,
            "{name} is checked after the second click"
        );
    }

    ctx.click_button("Send").await?;
    wait_for_answer(&ctx, "text=Hello&urgent=false&when=2026-12-24T18%3A30").await
}

/// What a browser without JavaScript does: `submit()` skips the `submit` event, so the app
/// doesn't send the form, the browser posts it and follows the redirect.
pub async fn browser_posts_the_form_without_the_app(ctx: Ctx) -> Result<()> {
    ctx.open("/submit").await?;

    ctx.js(&format!("document.querySelector(\"{FORM}\").submit()"))
        .await?;

    // Without the app, an unchecked checkbox isn't sent, and the date and time come from the
    // hidden field with the value the form was rendered with
    let expected = ctx.url("/submit?text=Hello&to=1&when=2026-12-24T18%3A30");
    ctx.wait_for("the redirect after the post", async || {
        Ok((ctx.current_url().await?.as_str() == expected).then_some(()))
    })
    .await?;
    ctx.wait_booted().await?;
    ctx.find(field("text")).await.map(|_| ())
}

pub async fn failure_shows_message_and_keeps_the_text(ctx: Ctx) -> Result<()> {
    ctx.allow_console("/story/nowhere");
    ctx.open("/submit").await?;

    let note = ctx.find(By::Css("input[name='note']")).await?;
    ctx.retype(&note, "Zażółć gęślą jaźń").await?;
    ctx.click_button("Send the note").await?;

    ctx.wait_for_text(FAILURE).await?;
    ensure!(
        ctx.value(&note).await? == "Zażółć gęślą jaźń",
        "the note was cleared"
    );
    ensure!(
        ctx.button("Send the note").await?.is_enabled().await?,
        "the button stays disabled after the failure"
    );
    Ok(())
}
