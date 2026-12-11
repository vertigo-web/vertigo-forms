//! Story "Chunked Upload": forms with a file, which the app sends in parts of 128 KB to the
//! storybook's server, receiving them with serwus (`vertigo_forms_e2e::endpoints`). Its answer
//! to the last part is an address with the size of the file, the sum of its bytes and how many
//! requests it came in.

use std::{path::PathBuf, time::Instant};

use actix_web::rt::time::sleep;
use vertigo_forms_e2e::{endpoints::BUSY_RETRY, prelude::*};

const WHOLE: &str = "/story/upload";
const FLAKY: &str = "/story/upload?flaky=true";
const BUSY: &str = "/story/upload?busy=true";
const STALL: &str = "/story/upload?stall=true";
const GAP: &str = "/story/upload?gap=true";
const EXPIRED: &str = "/story/upload?expired=true";
const LATE: &str = "/story/upload?late=true";
const LOST: &str = "/story/upload?lost=true";
const SMALL: &str = "/story/upload?max=1000";
const SLOW: &str = "/story/upload?slow=true";
const ANSWER: &str = "//p[starts-with(normalize-space(.), 'The server answered:')]";
const ANSWERS: &str = "//p[starts-with(normalize-space(.), 'Answers:')]";
const UNANSWERED: &str = "The file has gone, but no answer came. Check whether the server has \
    it before sending it again.";

/// Longer than a file of the tests takes to go on the machine, in parts or not, and than the
/// story waits before it sends a part again.
const SETTLE: Duration = Duration::from_millis(1000);

/// A file of `size` bytes, written for this test, and the sum of its bytes.
fn file(ctx: &Ctx, size: u32) -> Result<(PathBuf, u32)> {
    let bytes: Vec<u8> = (0..size).map(|i| (i * 7 % 251) as u8).collect();
    let sum = bytes
        .iter()
        .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
    let dir = ctx
        .env
        .work_dir
        .join("files")
        .join(ctx.name.replace("::", "__"));
    std::fs::create_dir_all(&dir).with_context(|| format!("can't create {}", dir.display()))?;
    let path = dir.join("notes.bin");
    std::fs::write(&path, bytes).with_context(|| format!("can't write {}", path.display()))?;
    Ok((path, sum))
}

fn in_form(action: &str, what: &str) -> By {
    By::Css(format!("form[action='{action}'] {what}"))
}

async fn pick(ctx: &Ctx, action: &str, path: &std::path::Path) -> Result<()> {
    ctx.find(in_form(action, "input[type=file]"))
        .await?
        .send_keys(path.to_string_lossy())
        .await?;
    Ok(())
}

async fn upload(ctx: &Ctx, action: &str) -> Result<()> {
    ctx.find(in_form(action, "button")).await?.click().await?;
    Ok(())
}

/// Two submits of the form at once, in one task of the page.
async fn submit_twice(ctx: &Ctx, action: &str) -> Result<()> {
    ctx.js(&format!(
        "const form = document.querySelector(\"form[action='{action}']\");
         form.requestSubmit();
         form.requestSubmit();"
    ))
    .await?;
    Ok(())
}

async fn wait_for_answer(ctx: &Ctx, answer: &str) -> Result<()> {
    ctx.wait_for_text_of(
        By::XPath(ANSWER.to_string()),
        &format!("The server answered: {answer}"),
    )
    .await
}

async fn button_enabled(ctx: &Ctx, action: &str) -> Result<bool> {
    Ok(ctx
        .find(in_form(action, "button"))
        .await?
        .is_enabled()
        .await?)
}

pub async fn file_goes_in_parts_and_the_page_stays(ctx: Ctx) -> Result<()> {
    ctx.open("/chunked_upload").await?;
    ctx.mark_document().await?;
    let (path, sum) = file(&ctx, 300_000)?;

    pick(&ctx, WHOLE, &path).await?;
    upload(&ctx, WHOLE).await?;

    // 128 KB, 128 KB and the rest
    wait_for_answer(
        &ctx,
        &format!("/chunked_upload?size=300000&sum={sum}&requests=3"),
    )
    .await?;
    ensure!(
        button_enabled(&ctx, WHOLE).await?,
        "the button stays disabled after the upload"
    );
    ctx.assert_same_document().await
}

pub async fn second_submit_while_sending_is_ignored(ctx: Ctx) -> Result<()> {
    ctx.open("/chunked_upload").await?;
    let (path, sum) = file(&ctx, 300_000)?;

    pick(&ctx, WHOLE, &path).await?;
    submit_twice(&ctx, WHOLE).await?;

    wait_for_answer(
        &ctx,
        &format!("/chunked_upload?size=300000&sum={sum}&requests=3"),
    )
    .await?;
    // A second upload, of the file under another id, would be answered as soon
    sleep(SETTLE).await;
    let answers = ctx.text_of(By::XPath(ANSWERS.to_string())).await?;
    ensure!(answers == "Answers: 1", "the file went twice: {answers}");
    Ok(())
}

pub async fn form_without_a_file_goes_once(ctx: Ctx) -> Result<()> {
    ctx.open("/chunked_upload").await?;

    submit_twice(&ctx, WHOLE).await?;

    wait_for_answer(&ctx, "/chunked_upload?error=no-file").await?;
    sleep(SETTLE).await;
    let answers = ctx.text_of(By::XPath(ANSWERS.to_string())).await?;
    ensure!(answers == "Answers: 1", "the form went twice: {answers}");
    Ok(())
}

/// The second part comes back from the server with 502, as from a proxy without it.
pub async fn a_part_cut_off_goes_again(ctx: Ctx) -> Result<()> {
    ctx.allow_console(FLAKY);
    ctx.open("/chunked_upload").await?;
    let (path, sum) = file(&ctx, 300_000)?;

    pick(&ctx, FLAKY, &path).await?;
    upload(&ctx, FLAKY).await?;

    ctx.wait_for_text("The connection broke - trying again…")
        .await?;
    wait_for_answer(
        &ctx,
        &format!("/chunked_upload?size=300000&sum={sum}&requests=4"),
    )
    .await
}

/// The second part comes back from the server four times as from serwus still receiving another
/// part of the file - `423 Locked`, to come again after a second: more than the 3 times a part
/// cut off goes again, and each time after as long as the server says, not the story's 100 ms.
pub async fn a_part_finding_the_server_busy_goes_again(ctx: Ctx) -> Result<()> {
    ctx.allow_console(BUSY);
    ctx.open("/chunked_upload").await?;
    let (path, sum) = file(&ctx, 300_000)?;

    pick(&ctx, BUSY, &path).await?;
    let started = Instant::now();
    upload(&ctx, BUSY).await?;

    ctx.wait_for_text("The server is still receiving the part sent before - trying again…")
        .await?;
    wait_for_answer(
        &ctx,
        &format!("/chunked_upload?size=300000&sum={sum}&requests=7"),
    )
    .await?;
    let took = started.elapsed();
    ensure!(
        took >= 4 * BUSY_RETRY,
        "the part went again sooner than the server said: {took:?}"
    );
    Ok(())
}

/// The second part gets no answer for longer than the story waits, a second, and serwus giving
/// it up (`408`) after it.
pub async fn a_part_nothing_moves_in_goes_again(ctx: Ctx) -> Result<()> {
    ctx.allow_console(STALL);
    ctx.open("/chunked_upload").await?;
    let (path, sum) = file(&ctx, 300_000)?;

    pick(&ctx, STALL, &path).await?;
    upload(&ctx, STALL).await?;

    ctx.wait_for_text("The connection broke - trying again…")
        .await?;
    wait_for_answer(
        &ctx,
        &format!("/chunked_upload?size=300000&sum={sum}&requests=4"),
    )
    .await
}

/// The third part finds the file on the server cut back to nothing, as if the server lost what
/// it had: serwus answers `409 Conflict` with how much it has, and the file goes on from there.
pub async fn a_part_after_a_gap_goes_on_from_where_the_server_is(ctx: Ctx) -> Result<()> {
    ctx.allow_console(GAP);
    ctx.open("/chunked_upload").await?;
    let (path, sum) = file(&ctx, 300_000)?;

    pick(&ctx, GAP, &path).await?;
    upload(&ctx, GAP).await?;

    // The three parts, and the file again from its first byte
    wait_for_answer(
        &ctx,
        &format!("/chunked_upload?size=300000&sum={sum}&requests=6"),
    )
    .await
}

/// The file is gone from the server before the second part, as serwus removes one nobody sent
/// more of for a long while (`410 Gone`): the upload ends, to start anew.
pub async fn a_file_gone_from_the_server_says_so(ctx: Ctx) -> Result<()> {
    ctx.allow_console(EXPIRED);
    ctx.open("/chunked_upload").await?;
    let (path, _) = file(&ctx, 300_000)?;

    pick(&ctx, EXPIRED, &path).await?;
    upload(&ctx, EXPIRED).await?;

    ctx.wait_for_text(
        "The server no longer has the parts sent so far. Try again to send the file anew.",
    )
    .await?;
    ensure!(
        button_enabled(&ctx, EXPIRED).await?,
        "the button stays disabled after the upload ended"
    );
    Ok(())
}

/// The server takes the whole file, and a proxy answers 502, as its connection to the server
/// broke: the last part goes again, finds no file (`410 Gone`), and the upload ends without an
/// answer rather than the file going twice.
pub async fn the_last_part_finding_no_file_when_sent_again_is_unanswered(ctx: Ctx) -> Result<()> {
    ctx.allow_console(LOST);
    ctx.open("/chunked_upload").await?;
    let (path, _) = file(&ctx, 300_000)?;

    pick(&ctx, LOST, &path).await?;
    upload(&ctx, LOST).await?;

    ctx.wait_for_text(UNANSWERED).await?;
    ensure!(
        button_enabled(&ctx, LOST).await?,
        "the button stays disabled without the answer"
    );
    Ok(())
}

/// The server takes the whole file and answers 504, as a proxy that gave up waiting for it. Sent
/// again, the last part would find the file gone (`410 Gone`).
pub async fn the_last_part_answered_late_is_not_sent_again(ctx: Ctx) -> Result<()> {
    ctx.allow_console(LATE);
    ctx.open("/chunked_upload").await?;
    let (path, _) = file(&ctx, 300_000)?;

    pick(&ctx, LATE, &path).await?;
    upload(&ctx, LATE).await?;

    ctx.wait_for_text(UNANSWERED).await?;
    ensure!(
        button_enabled(&ctx, LATE).await?,
        "the button stays disabled without the answer"
    );
    sleep(SETTLE).await;
    ensure!(
        ctx.page_text().await?.contains(UNANSWERED),
        "the last part went again: {}",
        ctx.page_text().await?
    );
    Ok(())
}

pub async fn a_file_refused_says_so(ctx: Ctx) -> Result<()> {
    ctx.allow_console(SMALL);
    ctx.open("/chunked_upload").await?;
    let (path, _) = file(&ctx, 5000)?;

    // A region new with the message, a screen reader wouldn't read out
    let region = format!("document.querySelector(\"form[action='{SMALL}'] [role=status]\")");
    ctx.js(&format!("{region}.dataset.before = 'upload'"))
        .await?;

    pick(&ctx, SMALL, &path).await?;
    upload(&ctx, SMALL).await?;

    ctx.wait_for_text("The server refused the file (status 413).")
        .await?;
    let kept = ctx.js(&format!("return {region}.dataset.before")).await?;
    ensure!(
        kept == json!("upload"),
        "the message came in a new status region"
    );
    ensure!(
        button_enabled(&ctx, SMALL).await?,
        "the button stays disabled after the refusal"
    );
    Ok(())
}

/// The form follows the answer to its address. Each part is answered half a second late, so
/// the upload is still going when the story is left.
pub async fn leaving_the_story_ends_the_upload(ctx: Ctx) -> Result<()> {
    ctx.open("/chunked_upload").await?;
    let (path, _) = file(&ctx, 300_000)?;

    pick(&ctx, SLOW, &path).await?;
    upload(&ctx, SLOW).await?;
    ctx.wait_for_text("Uploading:").await?;
    ctx.click_tab("Submit").await?;
    ctx.wait_for_path("/submit").await?;

    // Three parts, half a second each
    sleep(3 * SETTLE).await;
    let path = ctx.path().await?;
    ensure!(
        path == "/submit",
        "the upload went on and followed its answer: {path}"
    );
    Ok(())
}

/// What a browser without JavaScript does: `submit()` skips the `submit` event, so the browser
/// posts the whole file at once and follows the redirect.
pub async fn browser_posts_the_whole_file_without_the_app(ctx: Ctx) -> Result<()> {
    ctx.open("/chunked_upload").await?;
    let (path, sum) = file(&ctx, 300_000)?;

    pick(&ctx, WHOLE, &path).await?;
    ctx.js(&format!(
        "document.querySelector(\"form[action='{WHOLE}']\").submit()"
    ))
    .await?;

    let expected = ctx.url(&format!("/chunked_upload?size=300000&sum={sum}&requests=1"));
    ctx.wait_for("the redirect after the post", async || {
        Ok((ctx.current_url().await?.as_str() == expected).then_some(()))
    })
    .await
}
