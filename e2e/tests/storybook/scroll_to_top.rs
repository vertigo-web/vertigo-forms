//! Story "Scroll To Top".

use vertigo_forms_e2e::prelude::*;

/// Title of the button with the default params, shown 200 px down.
const DEFAULT: &str = "Scroll to top";
/// Title of the one in the other corner, shown as soon as the page moves.
const CUSTOM: &str = "Back to the top";

fn button(title: &str) -> By {
    By::Css(format!("button[title='{title}']"))
}

async fn scroll_to(ctx: &Ctx, y: u32) -> Result<()> {
    ctx.js(&format!("window.scrollTo(0, {y})")).await?;
    Ok(())
}

pub async fn hidden_at_the_top_and_shown_once_scrolled(ctx: Ctx) -> Result<()> {
    ctx.open("/scroll_to_top").await?;
    ctx.wait_for_displayed(button(DEFAULT), false).await?;
    ctx.wait_for_displayed(button(CUSTOM), false).await?;

    scroll_to(&ctx, 100).await?;
    ctx.wait_for_displayed(button(CUSTOM), true).await?;
    ensure!(
        !ctx.find(button(DEFAULT)).await?.is_displayed().await?,
        "the default button shows 100 px down"
    );

    scroll_to(&ctx, 300).await?;
    ctx.wait_for_displayed(button(DEFAULT), true).await?;

    scroll_to(&ctx, 0).await?;
    ctx.wait_for_displayed(button(DEFAULT), false).await?;
    ctx.wait_for_displayed(button(CUSTOM), false).await
}

pub async fn click_goes_back_to_the_top_smoothly(ctx: Ctx) -> Result<()> {
    ctx.open("/scroll_to_top").await?;
    ctx.mark_document().await?;
    scroll_to(&ctx, 1000).await?;
    ctx.wait_for_displayed(button(DEFAULT), true).await?;

    ctx.find(button(DEFAULT)).await?.click().await?;
    let right_after = ctx.scroll_y().await?;
    ensure!(right_after > 0.0, "the page jumped to the top");

    ctx.wait_for("the page to be back at the top", async || {
        Ok((ctx.scroll_y().await? == 0.0).then_some(()))
    })
    .await?;
    ctx.wait_for_displayed(button(DEFAULT), false).await?;
    ctx.assert_same_document().await
}

pub async fn less_motion_jumps_to_the_top(ctx: Ctx) -> Result<()> {
    ctx.cdp()
        .send_raw(
            "Emulation.setEmulatedMedia",
            json!({ "features": [{ "name": "prefers-reduced-motion", "value": "reduce" }] }),
        )
        .await?;
    ctx.open("/scroll_to_top").await?;
    scroll_to(&ctx, 1000).await?;
    ctx.wait_for_displayed(button(DEFAULT), true).await?;

    ctx.find(button(DEFAULT)).await?.click().await?;
    let right_after = ctx.scroll_y().await?;
    ensure!(
        right_after == 0.0,
        "the page went up smoothly: {right_after} px down right after the click"
    );
    Ok(())
}

/// The browser puts the page back where it was, maybe before the app has started.
pub async fn shown_after_a_reload_halfway_down(ctx: Ctx) -> Result<()> {
    ctx.open("/scroll_to_top").await?;
    scroll_to(&ctx, 1000).await?;
    ctx.wait_for_displayed(button(DEFAULT), true).await?;

    ctx.reload().await?;
    ctx.wait_for(
        "the browser to put the page back where it was",
        async || Ok((ctx.scroll_y().await? == 1000.0).then_some(())),
    )
    .await?;
    ctx.wait_for_displayed(button(DEFAULT), true).await
}
