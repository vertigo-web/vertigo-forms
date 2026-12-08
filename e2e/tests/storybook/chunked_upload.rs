//! Story "Chunked Upload": four forms with a file, which the app sends in parts of 128 KB to
//! the storybook's server, receiving them with serwus (`vertigo_forms_e2e::endpoints`). Its
//! answer to the last part is an address with the size of the file and the sum of its bytes.

use std::path::PathBuf;

use vertigo_forms_e2e::prelude::*;

const WHOLE: &str = "/story/upload";
const FLAKY: &str = "/story/upload?flaky=true";
const BUSY: &str = "/story/upload?busy=true";
const SMALL: &str = "/story/upload?max=1000";
const ANSWER: &str = "//p[starts-with(normalize-space(.), 'The server answered:')]";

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

pub async fn file_goes_in_parts_and_the_page_stays(ctx: Ctx) -> Result<()> {
    ctx.open("/chunked_upload").await?;
    ctx.mark_document().await?;
    let (path, sum) = file(&ctx, 300_000)?;

    pick(&ctx, WHOLE, &path).await?;
    upload(&ctx, WHOLE).await?;

    ctx.wait_for_text_of(
        By::XPath(ANSWER.to_string()),
        &format!("The server answered: /chunked_upload?size=300000&sum={sum}"),
    )
    .await?;
    ensure!(
        ctx.find(in_form(WHOLE, "button"))
            .await?
            .is_enabled()
            .await?,
        "the button stays disabled after the upload"
    );
    ctx.assert_same_document().await
}

/// The second part comes back from the server with 502, as from a proxy without it.
pub async fn a_part_cut_off_goes_again(ctx: Ctx) -> Result<()> {
    ctx.allow_console(FLAKY);
    ctx.open("/chunked_upload").await?;
    let (path, sum) = file(&ctx, 300_000)?;

    pick(&ctx, FLAKY, &path).await?;
    upload(&ctx, FLAKY).await?;

    ctx.wait_for_text_of(
        By::XPath(ANSWER.to_string()),
        &format!("The server answered: /chunked_upload?size=300000&sum={sum}"),
    )
    .await
}

/// The second part comes back from the server with 409, as from serwus still receiving another
/// part of the file.
pub async fn a_part_finding_the_server_busy_goes_again(ctx: Ctx) -> Result<()> {
    ctx.allow_console(BUSY);
    ctx.open("/chunked_upload").await?;
    let (path, sum) = file(&ctx, 300_000)?;

    pick(&ctx, BUSY, &path).await?;
    upload(&ctx, BUSY).await?;

    ctx.wait_for_text_of(
        By::XPath(ANSWER.to_string()),
        &format!("The server answered: /chunked_upload?size=300000&sum={sum}"),
    )
    .await
}

pub async fn a_file_refused_says_so(ctx: Ctx) -> Result<()> {
    ctx.allow_console(SMALL);
    ctx.open("/chunked_upload").await?;
    let (path, _) = file(&ctx, 5000)?;

    pick(&ctx, SMALL, &path).await?;
    upload(&ctx, SMALL).await?;

    ctx.wait_for_text("The server refused the file (status 413).")
        .await?;
    ensure!(
        ctx.find(in_form(SMALL, "button"))
            .await?
            .is_enabled()
            .await?,
        "the button stays disabled after the refusal"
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

    let expected = ctx.url(&format!("/chunked_upload?size=300000&sum={sum}"));
    ctx.wait_for("the redirect after the post", async || {
        Ok((ctx.current_url().await?.as_str() == expected).then_some(()))
    })
    .await
}
