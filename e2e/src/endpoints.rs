//! What the stories talk to on the server: the endpoints the story "Submit" posts its forms to,
//! and the one the story "Chunked Upload" sends its file to.

use std::{
    fs,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use actix_web::{
    HttpRequest, HttpResponse, ResponseError, http::header, mime, rt::time::sleep, web,
};
use anyhow::Result;
use serde::Deserialize;
use serde_json::{Value, json};
use serwus::{
    server::form::form_redirect,
    utils::{
        chunked_upload::{ChunkedUpload, Received},
        read_bytes::Multipart,
    },
};

/// Where the story "Submit" posts its form.
pub const SUBMIT_PATH: &str = "/story/submit";

/// How long the form endpoint waits before answering, so that a test sees the form being sent.
const SUBMIT_DELAY: Duration = Duration::from_millis(500);

/// Where the story "Submit" posts the note the server refuses.
pub const REFUSE_PATH: &str = "/story/refuse";

/// Why the server refuses the note: the text of its answer, which the story shows.
pub const REFUSAL: &str = "Notes are closed today";

/// Where the story "Chunked Upload" sends its file.
pub const UPLOAD_PATH: &str = "/story/upload";

/// The endpoints of the stories, served together with the storybook
/// (`vertigo_testing::serve::Server::start_with`).
pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route(SUBMIT_PATH, web::post().to(submit))
        .route(REFUSE_PATH, web::post().to(refuse))
        .route(UPLOAD_PATH, web::post().to(upload));
}

/// The note of the story "Submit", refused as a server refuses a field it can't take: with
/// `422 Unprocessable Content` and the reason as text.
async fn refuse() -> HttpResponse {
    HttpResponse::UnprocessableEntity()
        .content_type(mime::TEXT_PLAIN_UTF_8)
        .body(REFUSAL)
}

#[derive(Deserialize)]
struct UploadQuery {
    /// Cut off the second request of this endpoint, once.
    #[serde(default)]
    flaky: bool,
    /// Answer the second request of this endpoint with `409 Conflict`, once, as serwus does
    /// while it's still receiving another part of the file.
    #[serde(default)]
    busy: bool,
    /// The biggest file taken.
    max: Option<u64>,
}

/// Requests of `?flaky=true` so far. A suite has one test of it.
static FLAKY_REQUESTS: AtomicUsize = AtomicUsize::new(0);

/// Requests of `?busy=true` so far. A suite has one test of it.
static BUSY_REQUESTS: AtomicUsize = AtomicUsize::new(0);

/// The file of the story "Chunked Upload", whole or in parts, received by serwus, as an app's
/// server does it. The whole file goes back as an address with its size and the sum of its
/// bytes, so that a test sees what came, and is removed.
async fn upload(
    req: HttpRequest,
    query: web::Query<UploadQuery>,
    mut form: Multipart,
) -> HttpResponse {
    if query.flaky && FLAKY_REQUESTS.fetch_add(1, Ordering::Relaxed) == 1 {
        return HttpResponse::BadGateway().finish();
    }
    if query.busy && BUSY_REQUESTS.fetch_add(1, Ordering::Relaxed) == 1 {
        return HttpResponse::Conflict().finish();
    }

    let dir = std::env::temp_dir().join(format!("vertigo-forms-e2e-{}", std::process::id()));
    let uploads = match query.max {
        Some(max) => ChunkedUpload::new(dir).max_size(max),
        None => ChunkedUpload::new(dir),
    };

    match uploads.receive(req.headers(), &mut form).await {
        Ok(Some(Received::Part(part))) => part.response(),
        Ok(Some(Received::Whole(whole))) => {
            let bytes = fs::read(&whole.path).unwrap_or_default();
            let _ = fs::remove_file(&whole.path);
            let sum = bytes
                .iter()
                .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
            let location = format!("/chunked_upload?size={}&sum={sum}", whole.size);
            form_redirect(&req, &location)
        }
        Ok(None) => form_redirect(&req, "/chunked_upload?error=no-file"),
        // 400, 409, 413 or 500, as serwus answers
        Err(error) => error.error_response(),
    }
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
