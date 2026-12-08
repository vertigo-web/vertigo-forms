//! Story "Submit": a plain form - a text, a checkbox, `DateTimeInputs` and `Checks` of three
//! people - which the app sends, and a note the server refuses. The storybook's server answers
//! the form, after half a second, with an address carrying the fields it got, and the note with
//! why it's refused (`vertigo_forms_e2e::endpoints`).

use vertigo_forms_e2e::{
    endpoints::{REFUSAL, REFUSE_PATH},
    prelude::*,
};

const FORM: &str = "form[action='/story/submit']";
const ANSWER: &str = "//p[starts-with(normalize-space(.), 'The server answered:')]";
const ANSWERS: &str = "//p[starts-with(normalize-space(.), 'Answers:')]";
const FAILURE: &str = "Not sent, try again";

/// The fields as the story renders them, in the address the server answers with.
const INITIAL_FIELDS: &str = "text=Hello&to=1&urgent=false&when_date=2026-12-24&when_time=18%3A30";

fn field(name: &str) -> By {
    By::Css(format!("{FORM} input[name='{name}']"))
}

fn person(name: &str) -> By {
    By::XPath(format!(
        "//label[normalize-space(.)={}]/input",
        xpath_literal(name)
    ))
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

/// Waits until the form is sent: the button disabled while it's being sent, and enabled again
/// once the answer is followed.
async fn wait_until_sent(ctx: &Ctx) -> Result<()> {
    ctx.wait_for("the button to be disabled", async || {
        Ok((!ctx.button("Send").await?.is_enabled().await?).then_some(()))
    })
    .await?;
    ctx.wait_for("the button to be enabled again", async || {
        Ok(ctx.button("Send").await?.is_enabled().await?.then_some(()))
    })
    .await
}

pub async fn fields_go_as_json_and_the_page_stays(ctx: Ctx) -> Result<()> {
    ctx.open("/submit").await?;
    ctx.mark_document().await?;

    ctx.retype(&ctx.find(field("text")).await?, "Ala ma kota")
        .await?;
    ctx.find(field("urgent")).await?.click().await?;
    set_value(&ctx, field("when_date"), "2027-01-02").await?;
    set_value(&ctx, field("when_time"), "07:15").await?;
    ctx.find(person("Cid")).await?.click().await?;
    ctx.click_button("Send").await?;

    wait_for_answer(
        &ctx,
        "text=Ala+ma+kota&to=1&to=3&urgent=true&when_date=2027-01-02&when_time=07%3A15",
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
    wait_until_sent(&ctx).await?;

    // Sent together with the first, a second one would be answered with it, so before the end
    // of the next sending at the latest
    ctx.click_button("Send").await?;
    wait_until_sent(&ctx).await?;
    let answers = ctx.text_of(By::XPath(ANSWERS)).await?;
    ensure!(
        answers == "Answers: 2",
        "the second submit was sent as well: {answers}"
    );
    Ok(())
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
    wait_for_answer(
        &ctx,
        "text=Hello&urgent=false&when_date=2026-12-24&when_time=18%3A30",
    )
    .await
}

/// What a browser without JavaScript does: `submit()` skips the `submit` event, so the app
/// doesn't send the form, the browser posts it and follows the redirect.
pub async fn browser_posts_the_form_without_the_app(ctx: Ctx) -> Result<()> {
    ctx.open("/submit").await?;
    set_value(&ctx, field("when_date"), "2027-01-02").await?;
    set_value(&ctx, field("when_time"), "07:15").await?;

    ctx.js(&format!("document.querySelector(\"{FORM}\").submit()"))
        .await?;

    // Without the app, an unchecked checkbox isn't sent, and the date and the time go as they
    // are in their fields
    let expected = ctx.url("/submit?text=Hello&to=1&when_date=2027-01-02&when_time=07%3A15");
    ctx.wait_for("the redirect after the post", async || {
        Ok((ctx.current_url().await?.as_str() == expected).then_some(()))
    })
    .await?;
    ctx.wait_booted().await?;
    ctx.find(field("text")).await.map(|_| ())
}

/// What a visitor does with the form before the app starts: types into the text and picks
/// another day, both fields with a value from the server, checks "Urgent", which the server
/// rendered unchecked, and sends the message to Cid instead of Ann, checkboxes of `Checks`.
///
/// It runs in every new document before the page's own script, once the document is parsed.
/// The app can't have started by then: its wasm is only requested by the page's script, and
/// arrives in a later task.
const VISITOR: &str = r#"
    document.addEventListener('DOMContentLoaded', () => {
        const form = document.querySelector("form[action='/story/submit']");
        form.querySelector("input[name='text']").value = 'Typed before';
        form.querySelector("input[name='when_date']").value = '2027-01-02';
        form.querySelector("input[name='urgent']").checked = true;
        form.querySelector("input[name='to'][value='1']").checked = false;
        form.querySelector("input[name='to'][value='3']").checked = true;
        window.visitorWasFirst = window.__vertigo_hydration === undefined;
    });
"#;

/// What the fields the visitor changed show now.
const SHOWN: &str = r#"
    const form = document.querySelector(arguments[0]);
    return {
        text: form.querySelector("input[name='text']").value,
        when_date: form.querySelector("input[name='when_date']").value,
        urgent: form.querySelector("input[name='urgent']").checked,
        ann: form.querySelector("input[name='to'][value='1']").checked,
        cid: form.querySelector("input[name='to'][value='3']").checked,
    };
"#;

/// What the visitor did before the app started stays in the form once the app has, and the app
/// sends it: `field_text` and `field_checked` read the fields as they are now, and `Checks`
/// takes the checkboxes over as they are.
pub async fn what_the_visitor_did_before_the_app_started_is_sent(ctx: Ctx) -> Result<()> {
    ctx.cdp()
        .send_raw(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": VISITOR }),
        )
        .await?;
    ctx.open("/submit").await?;
    ensure!(
        ctx.js("return window.visitorWasFirst ?? null").await? == json!(true),
        "the visitor should have filled the form before the app started"
    );

    let shown = ctx.js_with(SHOWN, vec![json!(FORM)]).await?;
    ctx.click_button("Send").await?;
    let answer = ctx
        .wait_for("the answer", async || {
            let answer = ctx.text_of(By::XPath(ANSWER)).await?;
            Ok((answer != "The server answered:").then_some(answer))
        })
        .await?;

    // Both checked before failing, so that a failure tells all that was lost
    let expected_shown = json!({
        "text": "Typed before",
        "when_date": "2027-01-02",
        "urgent": true,
        "ann": false,
        "cid": true,
    });
    let expected_answer = "The server answered: \
        /submit?text=Typed+before&to=3&urgent=true&when_date=2027-01-02&when_time=18%3A30";
    ensure!(
        shown == expected_shown && answer == expected_answer,
        "what the visitor did before the app started is lost\n  \
         shown:    {shown}\n  \
         expected: {expected_shown}\n  \
         {answer}\n  \
         expected: {expected_answer}"
    );
    Ok(())
}

pub async fn failure_shows_message_and_keeps_the_text(ctx: Ctx) -> Result<()> {
    ctx.allow_console(REFUSE_PATH);
    ctx.open("/submit").await?;

    let note = ctx.find(By::Css("input[name='note']")).await?;
    ctx.retype(&note, "Zażółć gęślą jaźń").await?;
    ctx.click_button("Send the note").await?;

    ctx.wait_for_text(FAILURE).await?;
    ctx.wait_for_text(&format!("Why: {REFUSAL}")).await?;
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
