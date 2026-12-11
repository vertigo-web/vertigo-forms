//! What the stories talk to on the server: the endpoints the story "Submit" posts its forms to,
//! and the one the story "Chunked Upload" sends its file to.

use std::{
    collections::BTreeMap,
    fs,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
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
        chunked_upload::{CHUNK_ID, ChunkError, ChunkedUpload, Received},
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
    /// Answer the second to the fifth request of this endpoint, once, as serwus does while it's
    /// still receiving another part of the file - `423 Locked`, to come again after
    /// [`BUSY_RETRY`]: more times than a part cut off goes again.
    #[serde(default)]
    busy: bool,
    /// Keep the second request of this endpoint waiting, once, for longer than the story gives
    /// a part with nothing moving in it, and then give it up as serwus does (`408`).
    #[serde(default)]
    stall: bool,
    /// Cut the file back to nothing before the third request of this endpoint, once, as if the
    /// server lost what it had: serwus answers the part with `409 Conflict` and how much it has.
    #[serde(default)]
    gap: bool,
    /// Remove the file before the second request of this endpoint, once, as serwus does with
    /// one nobody sent more of for a long while: the part finds no file (`410 Gone`).
    #[serde(default)]
    expired: bool,
    /// Answer the first whole file with `504 Gateway Timeout`, once, as a proxy that gave up
    /// waiting for the server's answer.
    #[serde(default)]
    late: bool,
    /// Answer the first whole file with `502 Bad Gateway`, once, as a proxy whose connection to
    /// the server broke while the server took the file: sent again, the last part finds none.
    #[serde(default)]
    lost: bool,
    /// Answer each request half a second late.
    #[serde(default)]
    slow: bool,
    /// The biggest file taken.
    max: Option<u64>,
}

/// Requests of `?flaky=true`, `?busy=true`, `?stall=true`, `?gap=true` and `?expired=true`, and
/// files of `?late=true` and `?lost=true`, so far. A suite has one test of each.
static FLAKY_REQUESTS: AtomicUsize = AtomicUsize::new(0);
static BUSY_REQUESTS: AtomicUsize = AtomicUsize::new(0);
static STALL_REQUESTS: AtomicUsize = AtomicUsize::new(0);
static GAP_REQUESTS: AtomicUsize = AtomicUsize::new(0);
static EXPIRED_REQUESTS: AtomicUsize = AtomicUsize::new(0);
static LATE_FILES: AtomicUsize = AtomicUsize::new(0);
static LOST_FILES: AtomicUsize = AtomicUsize::new(0);

/// After how long `?busy=true` tells a part to come again.
pub const BUSY_RETRY: Duration = Duration::from_secs(1);

/// How long `?stall=true` keeps its request waiting.
const STALL: Duration = Duration::from_secs(3);

/// How late `?slow=true` answers.
const SLOW: Duration = Duration::from_millis(500);

/// How many requests each file in parts has come in so far, by its id.
static REQUESTS: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());

fn requests() -> MutexGuard<'static, BTreeMap<String, u32>> {
    REQUESTS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The file of the story "Chunked Upload", whole or in parts, received by serwus, as an app's
/// server does it. The whole file goes back as an address with its size, the sum of its bytes
/// and how many requests it came in, so that a test sees what came, and is removed with its
/// `Whole`, not taken.
async fn upload(
    req: HttpRequest,
    query: web::Query<UploadQuery>,
    payload: web::Payload,
) -> HttpResponse {
    let id = req
        .headers()
        .get(CHUNK_ID)
        .and_then(|id| id.to_str().ok())
        .map(str::to_string);
    if let Some(id) = &id {
        *requests().entry(id.clone()).or_default() += 1;
    }

    if query.slow {
        sleep(SLOW).await;
    }
    if query.flaky && FLAKY_REQUESTS.fetch_add(1, Ordering::Relaxed) == 1 {
        return answer_read(payload, HttpResponse::BadGateway().finish()).await;
    }
    if query.busy && (1..=4).contains(&BUSY_REQUESTS.fetch_add(1, Ordering::Relaxed)) {
        let busy = ChunkError::Busy {
            retry_after: BUSY_RETRY,
        };
        return answer_read(payload, busy.error_response()).await;
    }
    if query.stall && STALL_REQUESTS.fetch_add(1, Ordering::Relaxed) == 1 {
        // Neither the body is read nor an answer comes, until the browser gives up. One that
        // didn't gets serwus giving the part up
        sleep(STALL).await;
        return answer_read(payload, ChunkError::TimedOut(STALL).error_response()).await;
    }

    let dir = std::env::temp_dir().join(format!("vertigo-forms-e2e-{}", std::process::id()));
    // Where serwus collects the file of the parts
    let collected = id.as_ref().map(|id| dir.join(format!("upload-{id}.part")));
    if query.gap
        && GAP_REQUESTS.fetch_add(1, Ordering::Relaxed) == 2
        && let Some(collected) = &collected
    {
        let lost = fs::OpenOptions::new().write(true).open(collected);
        let _ = lost.and_then(|file| file.set_len(0));
    }
    if query.expired
        && EXPIRED_REQUESTS.fetch_add(1, Ordering::Relaxed) == 1
        && let Some(collected) = &collected
    {
        let _ = fs::remove_file(collected);
    }
    let uploads = match query.max {
        Some(max) => ChunkedUpload::new(dir).max_size(max),
        None => ChunkedUpload::new(dir),
    };

    let mut form = Multipart::new(req.headers(), payload);
    match uploads.receive(req.headers(), &mut form).await {
        Ok(Some(Received::Part(part))) => {
            // The first part, which the id comes in the answer to
            if id.is_none() {
                requests().insert(part.id.clone(), 1);
            }
            part.response()
        }
        Ok(Some(Received::Whole(whole))) => {
            let path = whole.path().to_path_buf();
            let bytes = match web::block(move || fs::read(path)).await {
                Ok(Ok(bytes)) => bytes,
                Ok(Err(err)) => return HttpResponse::InternalServerError().body(err.to_string()),
                Err(err) => return HttpResponse::InternalServerError().body(err.to_string()),
            };
            if query.late && LATE_FILES.fetch_add(1, Ordering::Relaxed) == 0 {
                return HttpResponse::GatewayTimeout().finish();
            }
            if query.lost && LOST_FILES.fetch_add(1, Ordering::Relaxed) == 0 {
                return HttpResponse::BadGateway().finish();
            }

            let sum = bytes
                .iter()
                .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
            // A file in one part came in one request, unless cut off
            let came_in = id.and_then(|id| requests().remove(&id)).unwrap_or(1);
            let location = format!(
                "/chunked_upload?size={}&sum={sum}&requests={came_in}",
                whole.size
            );
            form_redirect(&req, &location)
        }
        Ok(None) => form_redirect(&req, "/chunked_upload?error=no-file"),
        // 400, 408, 409, 410, 413, 415, 423 or 500, as serwus answers
        Err(error) => error.error_response(),
    }
}

/// `answer`, after the whole request has been read, as a proxy reads it before it answers: an
/// answer while the browser is still sending may reach it as a broken connection.
async fn answer_read(payload: web::Payload, answer: HttpResponse) -> HttpResponse {
    let _ = payload.to_bytes().await;
    answer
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
