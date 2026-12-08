use std::{future::Future, pin::Pin, rc::Rc};

use vertigo::{
    AutoJsJson, BrowserFile, Computed, Css, DomElementRef, DomNode, FormBody, RequestBuilder,
    ResponseBody, UploadProgress, Value, css, dom, get_driver, transaction,
};

use crate::FormRedirect;

/// The header with the id under which the server collects the file, missing in the first part,
/// as `serwus::utils::chunked_upload` reads it.
pub const CHUNK_ID: &str = "Chunk-Id";
/// The header with the byte of the file a part is from.
pub const CHUNK_OFFSET: &str = "Chunk-Offset";
/// The header with how many bytes the whole file has.
pub const CHUNK_TOTAL: &str = "Chunk-Total";

/// Where an upload of [`ChunkedUpload`] is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UploadStatus {
    /// Nothing is being sent.
    #[default]
    Idle,
    /// `sent` bytes of the file's `total` have gone.
    Sending { sent: u64, total: u64 },
    /// A part was cut off on its way, or came while the server was still receiving another one
    /// of the file, and goes again after a while, for the `attempt`-th time.
    Retrying { attempt: u32 },
    /// The whole file has gone, the server checks it before it answers.
    Checking,
    /// The server answered with `status`, not taking the file or a part of it.
    Refused { status: u32 },
    /// A part was cut off on its way, or found the server busy, more times than it may go again.
    Broken,
}

impl UploadStatus {
    fn busy(&self) -> bool {
        matches!(
            self,
            Self::Sending { .. } | Self::Retrying { .. } | Self::Checking
        )
    }

    /// What the status says in English, see [`ChunkedUploadParams::message`].
    pub fn message(&self) -> String {
        match self {
            Self::Idle => String::new(),
            Self::Sending { sent, total } => format!(
                "Uploading: {}% ({} of {}). Don't close the tab.",
                percent(*sent, *total),
                amount(*sent),
                amount(*total)
            ),
            Self::Retrying { .. } => "The connection broke - trying again…".to_string(),
            Self::Checking => "Uploaded. The server checks the file…".to_string(),
            Self::Refused { status } => format!("The server refused the file (status {status})."),
            Self::Broken => "The upload broke off. Check the connection and try again.".to_string(),
        }
    }
}

/// How much of `total` is `sent`, in whole percent.
fn percent(sent: u64, total: u64) -> u64 {
    100 * sent / total.max(1)
}

/// Bytes in whole megabytes, or kilobytes below one megabyte - in integers, as formatting floats
/// would take about 17 KB of an app's wasm.
fn amount(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    match bytes {
        bytes if bytes >= MB => format!("{} MB", bytes / MB),
        bytes => format!("{} KB", bytes.div_ceil(KB)),
    }
}

/// How [`ChunkedUpload`] sends a file, and what it shows meanwhile.
#[derive(Clone)]
pub struct ChunkedUploadParams {
    /// How many bytes of the file a part has. A proxy in front of the server may take only so
    /// much in one request, f. ex. Cloudflare 100 MB.
    pub chunk_size: u64,
    /// How many times a part cut off on its way, or finding the server busy, goes again.
    pub retries: u32,
    /// How many milliseconds after that a part goes again.
    pub retry_delay: u32,
    /// What [`ChunkedUpload::view`] says of a status. English by default
    /// ([`UploadStatus::message`]).
    pub message: Rc<dyn Fn(&UploadStatus) -> String>,
    /// How the bar of [`ChunkedUpload::view`] looks.
    pub progress_css: Css,
}

impl Default for ChunkedUploadParams {
    /// Parts of 32 MiB, each sent again up to 3 times, 3 seconds after it was cut off.
    fn default() -> Self {
        Self {
            chunk_size: 32 * 1024 * 1024,
            retries: 3,
            retry_delay: 3000,
            message: Rc::new(UploadStatus::message),
            progress_css: css! {"
                display: block;
                width: 100%;
                margin-top: 12px;
            "},
        }
    }
}

/// What follows the answer to the last part.
type Follow = Rc<dyn Fn(String) -> Pin<Box<dyn Future<Output = ()>>>>;

/// A plain `<form method="post" enctype="multipart/form-data">` with a file, which the app
/// sends in parts, without loading the page anew - for a file bigger than a proxy in front of
/// the server takes in one request.
///
/// Without JavaScript, or before the app starts, the browser posts the form with the whole
/// file, and the server redirects back. Once the app runs, [`ChunkedUpload::handler`] in
/// `on_submit` of the form sends the file picked in its file input in parts of
/// [`ChunkedUploadParams::chunk_size`], each a form of its own with the fields of the app,
/// asking for JSON. Where a part belongs go in headers: [`CHUNK_ID`] - under which id the
/// server collects the file, given by the server and missing in the first part,
/// [`CHUNK_OFFSET`] and [`CHUNK_TOTAL`]. The content of the file stays in the browser, never
/// going through the wasm, so it may have gigabytes.
///
/// The server answers a part with `{"id": "...", "received": 1024}` and the last one, as any
/// form sent by an app, with the address it would redirect a browser to ([`FormRedirect`]),
/// which `follow` does what it takes with - `serwus::utils::chunked_upload` and
/// `serwus::server::form::form_redirect` answer so. A part cut off on its way, with no answer
/// or an answer of a proxy without the server (502-504, 520-527), goes again from the same byte,
/// and so does one the server answers with `409 Conflict`: it's still receiving another part of
/// the file, f. ex. the one cut off. Another refusal, f. ex. `400` of a part that doesn't fit
/// the file on the server, ends the upload: it starts anew from the first byte when the form is
/// sent again.
///
/// [`ChunkedUpload::view`] shows a bar and a message of how it goes, and
/// [`ChunkedUpload::disabled`] keeps the button disabled meanwhile.
///
/// ```
/// use vertigo::{dom, dom_element, get_driver};
/// use vertigo_forms::{ChunkedUpload, ChunkedUploadParams};
///
/// let input = dom_element! { <input type="file" name="file" required="required" /> };
/// let upload = ChunkedUpload::new(ChunkedUploadParams::default());
/// let on_submit = upload.handler(
///     "/upload",
///     input.get_ref(),
///     "file",
///     Vec::new,
///     |location| async move { get_driver().history_push(&location) },
/// );
///
/// dom! {
///     <form method="post" action="/upload" enctype="multipart/form-data" {on_submit}>
///         {input}
///         <button type="submit" disabled={upload.disabled()}>"Upload"</button>
///         {upload.view()}
///     </form>
/// };
/// ```
#[derive(Clone)]
pub struct ChunkedUpload {
    status: Value<UploadStatus>,
    params: Rc<ChunkedUploadParams>,
}

impl ChunkedUpload {
    pub fn new(params: ChunkedUploadParams) -> Self {
        Self {
            status: Value::default(),
            params: Rc::new(params),
        }
    }

    /// `on_submit` of the form posted to `action` (the same as its `action` attribute): the
    /// file picked in `input` goes in the field `file_field`, after the fields `fields` gives
    /// at the moment of sending, and `follow` does with the address from the answer to the last
    /// part what a browser would do after a redirect.
    ///
    /// With no file picked, or an empty one, the form goes at once, with what it has.
    pub fn handler<F, Fut>(
        &self,
        action: impl Into<String>,
        input: DomElementRef,
        file_field: impl Into<String>,
        fields: impl Fn() -> Vec<(String, String)> + 'static,
        follow: F,
    ) -> impl Fn() + 'static
    where
        F: Fn(String) -> Fut + 'static,
        Fut: Future<Output = ()> + 'static,
    {
        let follow: Follow = Rc::new(move |location| Box::pin(follow(location)));
        self.thin_handler(
            action.into(),
            input,
            file_field.into(),
            Box::new(fields),
            follow,
        )
    }

    /// [`Self::handler`] with the fields and the follow-up as trait objects, so that its code
    /// is in the wasm once, not once for each form of the app.
    fn thin_handler(
        &self,
        action: String,
        input: DomElementRef,
        file_field: String,
        fields: Box<dyn Fn() -> Vec<(String, String)>>,
        follow: Follow,
    ) -> impl Fn() + 'static {
        let upload = self.clone();
        let target = Rc::new(Target { action, file_field });
        move || {
            if transaction(|context| upload.status.get(context)).busy() {
                return;
            }
            let file = input.files().into_iter().next();
            get_driver().spawn(
                upload
                    .clone()
                    .send(target.clone(), file, fields(), follow.clone()),
            );
        }
    }

    async fn send(
        self,
        target: Rc<Target>,
        file: Option<BrowserFile>,
        fields: Vec<(String, String)>,
        follow: Follow,
    ) {
        let form = fields.iter().fold(FormBody::new(), |form, (name, value)| {
            form.text(name, value)
        });

        let file = match file {
            Some(file) if file.size() > 0 => file,
            // The form as it is: the server tells what's missing
            other => {
                let form = match &other {
                    Some(file) => form.file(&target.file_field, file),
                    None => form,
                };
                let answer = self
                    .part(&target.action, form, None::<(Place, fn(UploadProgress))>)
                    .await;
                return self.finish(answer, follow).await;
            }
        };

        let total = file.size();
        let chunk_size = self.params.chunk_size.max(1);
        let mut id = String::new();
        let mut offset = 0;
        self.status.set(UploadStatus::Sending { sent: 0, total });

        loop {
            let end = (offset + chunk_size).min(total);
            let mut attempt = 0;
            let answer = loop {
                let part = form
                    .clone()
                    .file_slice(&target.file_field, &file, offset..end);
                let place = Place {
                    id: &id,
                    offset,
                    total,
                };
                let progress = self.progress(offset, end, total);
                match self
                    .part(&target.action, part, Some((place, progress)))
                    .await
                {
                    Answer::Broken | Answer::Busy if attempt < self.params.retries => {
                        attempt += 1;
                        self.status.set(UploadStatus::Retrying { attempt });
                        get_driver().sleep(self.params.retry_delay).await;
                    }
                    answer => break answer,
                }
            };

            match answer {
                Answer::Part { id: next, received } if end < total && received == end => {
                    id = next;
                    offset = end;
                }
                Answer::Part { .. } => {
                    self.status.set(UploadStatus::Refused { status: 200 });
                    return;
                }
                answer => return self.finish(answer, follow).await,
            }
        }
    }

    /// What tells the status how much of the part from `offset` to `end` of the file's `total`
    /// has gone. The last part gone whole, the server checks the file.
    fn progress(&self, offset: u64, end: u64, total: u64) -> impl Fn(UploadProgress) + 'static {
        let status = self.status.clone();
        move |progress: UploadProgress| {
            let sent = offset + progress.sent.min(end - offset);
            if end == total && progress.sent >= progress.total {
                status.set(UploadStatus::Checking);
            } else {
                status.set(UploadStatus::Sending { sent, total });
            }
        }
    }

    async fn finish(&self, answer: Answer, follow: Follow) {
        match answer {
            Answer::Location(location) => {
                follow(location).await;
                self.status.set(UploadStatus::Idle);
            }
            Answer::Part { .. } => self.status.set(UploadStatus::Refused { status: 200 }),
            Answer::Refused(status) => self.status.set(UploadStatus::Refused { status }),
            Answer::Broken | Answer::Busy => self.status.set(UploadStatus::Broken),
        }
    }

    /// One form to `action`, asking for JSON: a part, where `part` says, or the whole form.
    async fn part(
        &self,
        action: &str,
        form: FormBody,
        part: Option<(Place<'_>, impl Fn(UploadProgress) + 'static)>,
    ) -> Answer {
        let request = RequestBuilder::post(action).set_header("Accept", "application/json");
        let request = match part {
            Some((place, progress)) => {
                let request = match place.id {
                    "" => request,
                    id => request.set_header(CHUNK_ID, id),
                };
                request
                    .set_header(CHUNK_OFFSET, place.offset.to_string())
                    .set_header(CHUNK_TOTAL, place.total.to_string())
                    .on_upload_progress(progress)
            }
            None => request,
        };

        let response = request.body_form(form).call().await;
        match response.status() {
            None => Answer::Broken,
            Some(status) if is_broken(status) => Answer::Broken,
            Some(409) => Answer::Busy,
            Some(200) => response
                .into(|_, body| Some(Ok(Answer::of(body))))
                .unwrap_or(Answer::Refused(200)),
            Some(status) => Answer::Refused(status),
        }
    }

    pub fn status(&self) -> Computed<UploadStatus> {
        self.status.to_computed()
    }

    /// The `disabled` attribute of the button sending the form: there while the file goes.
    pub fn disabled(&self) -> Computed<Option<String>> {
        self.status
            .map(|status| status.busy().then(|| "disabled".to_string()))
    }

    /// A bar of how much of the file has gone, and what [`ChunkedUploadParams::message`] says
    /// of the status - nothing while nothing is being sent.
    pub fn view(&self) -> DomNode {
        let params = self.params.clone();
        self.status.render_value_option(move |status| {
            let message = (params.message)(&status);
            let css = params.progress_css.clone();
            let bar = match status {
                UploadStatus::Sending { sent, total } => Some(dom! {
                    <progress {css} max={total.to_string()} value={sent.to_string()} />
                }),
                UploadStatus::Checking => Some(dom! { <progress {css} /> }),
                _ => None,
            };
            (status != UploadStatus::Idle).then(|| {
                dom! {
                    <div>
                        {..bar}
                        <p role="status">{message}</p>
                    </div>
                }
            })
        })
    }
}

/// Where a part belongs in the file, as its headers tell the server.
struct Place<'a> {
    /// Empty in the first part.
    id: &'a str,
    offset: u64,
    total: u64,
}

/// Where a form goes.
struct Target {
    action: String,
    file_field: String,
}

/// What the server answered a form.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// The address to go to: the last part, or a form refused with the reason in the address.
    Location(String),
    /// A part taken, more to come.
    Part {
        id: String,
        received: u64,
    },
    Refused(u32),
    /// No answer, or one of a proxy without the server.
    Broken,
    /// The server is still receiving another part of the file.
    Busy,
}

#[derive(AutoJsJson)]
struct PartAnswer {
    id: String,
    received: u64,
}

impl Answer {
    fn of(body: ResponseBody) -> Self {
        if let Ok(redirect) = body.clone().into::<FormRedirect>() {
            return Self::Location(redirect.location);
        }
        match body.into::<PartAnswer>() {
            Ok(PartAnswer { id, received }) => Self::Part { id, received },
            Err(_) => Self::Refused(200),
        }
    }
}

/// No answer of the server, but of a proxy before it: 502-504 of f. ex. nginx, 520-527 of
/// Cloudflare.
fn is_broken(status: u32) -> bool {
    (502..=504).contains(&status) || (520..=527).contains(&status)
}

#[cfg(test)]
mod tests {
    use vertigo::JsJson;

    use super::*;

    fn json(value: impl vertigo::JsJsonSerialize) -> ResponseBody {
        ResponseBody::Json(value.to_json())
    }

    #[test]
    fn the_answer_to_a_part_and_to_the_last_one() {
        let part = PartAnswer {
            id: "0123456789abcdef".to_string(),
            received: 1024,
        };
        assert_eq!(
            Answer::of(json(part)),
            Answer::Part {
                id: "0123456789abcdef".to_string(),
                received: 1024
            }
        );

        let redirect = FormRedirect {
            location: "/notes/?added".to_string(),
        };
        assert_eq!(
            Answer::of(json(redirect)),
            Answer::Location("/notes/?added".to_string())
        );

        assert_eq!(Answer::of(json(JsJson::True)), Answer::Refused(200));
        assert_eq!(
            Answer::of(ResponseBody::Text("<html>".to_string())),
            Answer::Refused(200)
        );
    }

    #[test]
    fn a_proxy_without_the_server() {
        for status in [502, 503, 504, 520, 524, 527] {
            assert!(is_broken(status), "{status}");
        }
        for status in [200, 400, 413, 500, 505, 519, 528] {
            assert!(!is_broken(status), "{status}");
        }
    }

    #[test]
    fn messages_without_floats() {
        let sending = UploadStatus::Sending {
            sent: 3 * 1024 * 1024 + 1,
            total: 10 * 1024 * 1024,
        };
        assert_eq!(
            sending.message(),
            "Uploading: 30% (3 MB of 10 MB). Don't close the tab."
        );
        assert_eq!(amount(1500), "2 KB");
        assert_eq!(percent(0, 0), 0, "an empty file doesn't divide by zero");
        assert_eq!(UploadStatus::Idle.message(), "");
    }

    #[test]
    fn busy_while_the_file_goes() {
        assert!(UploadStatus::Sending { sent: 0, total: 1 }.busy());
        assert!(UploadStatus::Retrying { attempt: 1 }.busy());
        assert!(UploadStatus::Checking.busy());
        assert!(!UploadStatus::Idle.busy());
        assert!(!UploadStatus::Broken.busy());
        assert!(!UploadStatus::Refused { status: 413 }.busy());
    }
}
