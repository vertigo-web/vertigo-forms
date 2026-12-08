//! What the stories talk to on the server: the endpoint the story "Submit" posts its form to.

use std::time::Duration;

use actix_web::{HttpRequest, HttpResponse, http::header, rt::time::sleep, web};
use anyhow::Result;
use serde_json::{Value, json};

/// Where the story "Submit" posts its form.
pub const SUBMIT_PATH: &str = "/story/submit";

/// How long the form endpoint waits before answering, so that a test sees the form being sent.
const SUBMIT_DELAY: Duration = Duration::from_millis(500);

/// The endpoints of the stories, served together with the storybook
/// (`vertigo_testing::serve::Server::start_with`).
pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route(SUBMIT_PATH, web::post().to(submit));
}

/// The form of the story "Submit", as a server answers a form both a browser and an app send:
/// a browser gets redirected (`303 See Other`), an app asking for JSON gets the address. The
/// address is the story's with the fields in the query, sorted by name, so that a test sees
/// what came.
async fn submit(req: HttpRequest, body: web::Bytes) -> HttpResponse {
    sleep(SUBMIT_DELAY).await;

    let fields = match fields(&req, &body) {
        Ok(fields) => fields,
        Err(err) => return HttpResponse::BadRequest().body(err.to_string()),
    };
    let query = match serde_urlencoded::to_string(&fields) {
        Ok(query) => query,
        Err(err) => return HttpResponse::InternalServerError().body(err.to_string()),
    };
    let location = format!("/submit?{query}");

    let wants_json = req
        .headers()
        .get(header::ACCEPT)
        .is_some_and(|accept| accept == "application/json");
    if wants_json {
        HttpResponse::Ok().json(json!({ "location": location }))
    } else {
        HttpResponse::SeeOther()
            .insert_header((header::LOCATION, location))
            .finish()
    }
}

/// The fields sent: of a JSON object, its arrays as one field for each element, or of
/// a urlencoded form.
fn fields(req: &HttpRequest, body: &[u8]) -> Result<Vec<(String, String)>> {
    let json = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|content_type| content_type.to_str().ok())
        .is_some_and(|content_type| content_type.starts_with("application/json"));

    let mut fields: Vec<(String, String)> = match json {
        true => match serde_json::from_slice(body)? {
            Value::Object(object) => object
                .into_iter()
                .flat_map(|(name, value)| {
                    let values = match value {
                        Value::Array(values) => values,
                        value => vec![value],
                    };
                    values
                        .into_iter()
                        .map(move |value| (name.clone(), text(value)))
                })
                .collect(),
            other => anyhow::bail!("not an object: {other}"),
        },
        false => serde_urlencoded::from_bytes(body)?,
    };
    fields.sort_by(|(a, _), (b, _)| a.cmp(b));
    Ok(fields)
}

/// A value of a JSON field as a form would send it.
fn text(value: Value) -> String {
    match value {
        Value::String(text) => text,
        other => other.to_string(),
    }
}
