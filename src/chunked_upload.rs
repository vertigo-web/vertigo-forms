use std::{
    future::Future,
    pin::Pin,
    rc::{Rc, Weak},
    time::Duration,
};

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
    /// The form goes whole, at once: with no file picked in it, or an empty one.
    Submitting,
    /// `sent` bytes of the file's `total` have gone.
    Sending { sent: u64, total: u64 },
    /// A part was cut off on its way, nothing moved in it for
    /// [`ChunkedUploadParams::idle_timeout`], or the server gave up waiting for it (`408`), and
    /// goes again after a while, for the `attempt`-th time.
    Retrying { attempt: u32 },
    /// A part came while the server was still receiving another one of the file, f. ex. the one
    /// cut off (`423 Locked`), and goes again after as long as the server says, for the
    /// `attempt`-th time.
    Waiting { attempt: u32 },
    /// The whole file has gone, the server checks it before it answers.
    Checking,
    /// The server answered with `status`, not taking the file or a part of it.
    Refused { status: u32 },
    /// The server answered with something else than an address, or than a part that fits the
    /// file.
    Unexpected,
    /// A part was cut off more times than it may go again.
    Broken,
    /// The server was still receiving another part of the file after
    /// [`ChunkedUploadParams::busy_wait`].
    ServerBusy,
    /// The server has no more of the file, f. ex. removed after no part of it came for a long
    /// while (`410 Gone`): it starts anew from the first byte when the form is sent again.
    Expired,
    /// The whole file has gone, but no answer came: the server may have it. It isn't sent again
    /// by itself, so that the server doesn't take it twice.
    Unanswered,
}

impl UploadStatus {
    fn busy(&self) -> bool {
        matches!(
            self,
            Self::Submitting
                | Self::Sending { .. }
                | Self::Retrying { .. }
                | Self::Waiting { .. }
                | Self::Checking
        )
    }

    /// What the status says in English, see [`ChunkedUploadParams::message`].
    pub fn message(&self) -> String {
        match self {
            Self::Idle => String::new(),
            Self::Submitting => "Sending the form…".to_string(),
            Self::Sending { sent, total } => {
                let (sent_amount, total_amount) = amounts(*sent, *total);
                format!(
                    "Uploading: {}% ({sent_amount} of {total_amount}). Don't close the tab.",
                    percent(*sent, *total),
                )
            }
            Self::Retrying { .. } => "The connection broke - trying again…".to_string(),
            Self::Waiting { .. } => {
                "The server is still receiving the part sent before - trying again…".to_string()
            }
            Self::Checking => "Uploaded. The server checks the file…".to_string(),
            Self::Refused { status } => format!("The server refused the file (status {status})."),
            Self::Unexpected => "The server's answer makes no sense here. Try again.".to_string(),
            Self::Broken => "The upload broke off. Check the connection and try again.".to_string(),
            Self::ServerBusy => {
                "The server is still busy with the file. Try again in a while.".to_string()
            }
            Self::Expired => {
                "The server no longer has the parts sent so far. Try again to send the file anew."
                    .to_string()
            }
            Self::Unanswered => "The file has gone, but no answer came. Check whether the server \
                has it before sending it again."
                .to_string(),
        }
    }
}

/// How much of `total` is `sent`, in whole percent.
fn percent(sent: u64, total: u64) -> u64 {
    100 * sent / total.max(1)
}

/// `sent` and `total`, both in the unit of which `total` has at least ten - bytes, kilobytes or
/// megabytes, rounded down - in integers, as formatting floats would take about 17 KB of an
/// app's wasm.
fn amounts(sent: u64, total: u64) -> (String, String) {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    let (unit, name) = match total {
        total if total >= 10 * MB => (MB, "MB"),
        total if total >= 10 * KB => (KB, "KB"),
        _ => (1, "B"),
    };
    (
        format!("{} {name}", sent / unit),
        format!("{} {name}", total / unit),
    )
}

/// How [`ChunkedUpload`] sends a file, and what it shows meanwhile.
#[derive(Clone)]
pub struct ChunkedUploadParams {
    /// How many bytes of the file a part has. A proxy in front of the server may take only so
    /// much in one request, f. ex. Cloudflare 100 MB.
    pub chunk_size: u64,
    /// How many times a part cut off on its way goes again.
    pub retries: u32,
    /// How many milliseconds after that a part goes again, and after it found the server busy,
    /// unless the server says after how long.
    pub retry_delay: u32,
    /// For how many milliseconds a part goes again while the server answers that it's still
    /// receiving another part of the file (`423 Locked`), each time after as long as the server
    /// says, or [`Self::retry_delay`]. Longer than the server waits for a part that stopped
    /// coming - `idle_timeout` of `serwus::utils::chunked_upload::ChunkedUpload`, 60 s by
    /// default: a part cut off on its way without the server knowing keeps the file that long.
    pub busy_wait: u32,
    /// After how many milliseconds of nothing moving in a part - no byte of it going up, no
    /// answer coming - it's given up as cut off (`RequestBuilder::idle_timeout`). Shorter than
    /// the server waits for a part that stopped coming, so that the browser gives it up first,
    /// and longer than the server takes to check the whole file before it answers.
    pub idle_timeout: u32,
    /// What [`ChunkedUpload::view`] says of a status. English by default
    /// ([`UploadStatus::message`]).
    pub message: Rc<dyn Fn(&UploadStatus) -> String>,
    /// How the bar of [`ChunkedUpload::view`] looks.
    pub progress_css: Css,
}

impl Default for ChunkedUploadParams {
    /// Parts of 32 MiB, each sent again up to 3 times, 3 seconds after it was cut off, or every
    /// 3 seconds for 2 minutes while the server is still receiving another one, and given up
    /// after 30 seconds with nothing moving in it.
    fn default() -> Self {
        Self {
            chunk_size: 32 * 1024 * 1024,
            retries: 3,
            retry_delay: 3000,
            busy_wait: 120_000,
            idle_timeout: 30_000,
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
/// going through the wasm, so it may have gigabytes. The input takes one file: of more picked
/// (`multiple`), only the first goes.
///
/// The server answers a part with `{"id": "...", "received": 1024}` and the last one, as any
/// form sent by an app, with the address it would redirect a browser to ([`FormRedirect`]),
/// which `follow` does what it takes with - `serwus::utils::chunked_upload` and
/// `serwus::server::form::form_redirect` answer so.
///
/// A part cut off on its way goes again from the same byte, up to
/// [`ChunkedUploadParams::retries`] times: with no answer, with nothing moving in it for
/// [`ChunkedUploadParams::idle_timeout`], with an answer of a proxy without the server
/// (502-504, 520-527), or of the server which gave up waiting for it (`408`). One the server
/// answers with `423 Locked` goes again for [`ChunkedUploadParams::busy_wait`], after as long
/// as the server says: the server is still receiving another part of the file, f. ex. the one
/// cut off. After `409 Conflict` - the server has less of the file than the part comes after,
/// f. ex. as a part sent before came late and cut the file back - the file goes on from where
/// the server is, up to `retries` times in an upload.
///
/// The last part isn't sent again once it has wholly gone and no answer came, nor after a proxy
/// gave up waiting for the server's answer (504, 524), nor once it found no file on the server
/// when sent again (`410 Gone`), which the time before may have made whole: the server may have
/// taken the file, and would take it twice ([`UploadStatus::Unanswered`]). `410` otherwise - the
/// server no longer has the file ([`UploadStatus::Expired`]) - and another refusal, f. ex. `400`
/// of a part that doesn't fit the file on the server, end the upload: it starts anew from the
/// first byte when the form is sent again.
///
/// The upload ends with the form: once it's gone from the page, no part goes any more and
/// `follow` isn't called. The part on its way then still goes, until it's answered or given up.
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
    /// With no file picked, or an empty one, the form goes at once, with what it has. A submit
    /// while the form is being sent is ignored. Dropping the handler, as the form does when it
    /// leaves the page, ends the upload.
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
        // Its uploads hold it weakly: dropped with the handler, it ends them
        let form = Rc::new(());
        move || {
            if transaction(|context| upload.status.get(context)).busy() {
                return;
            }
            let file = input.files().into_iter().next();
            // Busy before the task starts, which is later, so that a second submit meanwhile
            // is ignored
            upload.status.set(match &file {
                Some(file) if file.size() > 0 => UploadStatus::Sending {
                    sent: 0,
                    total: file.size(),
                },
                _ => UploadStatus::Submitting,
            });
            let task = Task {
                upload: upload.clone(),
                form: Rc::downgrade(&form),
            };
            get_driver().spawn(task.send(target.clone(), file, fields(), follow.clone()));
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
    /// of the status - nothing while nothing is being sent. The message is in a `role="status"`
    /// region, there all the time, so that a screen reader reads out each new one.
    pub fn view(&self) -> DomNode {
        let params = self.params.clone();
        let message = self.status.map(move |status| (params.message)(&status));
        let paragraph = message
            .map(|message| !message.is_empty())
            .render_value_option({
                let message = message.clone();
                move |shown| shown.then(|| dom! { <p>{&message}</p> })
            });

        let hidden = self.status.map(|status| match status {
            UploadStatus::Sending { .. } | UploadStatus::Checking => None,
            _ => Some("display: none".to_string()),
        });
        // Without them, while the server checks the file, the bar shows it's busy
        let max = self.status.map(|status| match status {
            UploadStatus::Sending { total, .. } => Some(total.to_string()),
            _ => None,
        });
        let value = self.status.map(|status| match status {
            UploadStatus::Sending { sent, .. } => Some(sent.to_string()),
            _ => None,
        });
        let css = self.params.progress_css.clone();

        dom! {
            <div>
                <progress {css} style={hidden} {max} {value} />
                <div role="status">{paragraph}</div>
            </div>
        }
    }
}

/// One upload, of the form whose handler started it.
struct Task {
    upload: ChunkedUpload,
    form: Weak<()>,
}

impl Task {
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
                let answer = self.part(&target.action, form, None).await;
                if self.abandoned() {
                    return;
                }
                return self.finish(answer, &follow).await;
            }
        };

        let total = file.size();
        let chunk_size = self.upload.params.chunk_size.max(1);
        let mut id = String::new();
        let mut offset = 0;
        // How many times the file went on from where the server was, behind the parts sent
        let mut resumed = 0;

        loop {
            let place = Place {
                id: &id,
                offset,
                end: (offset + chunk_size).min(total),
                total,
            };
            let Some(answer) = self.part_of(&target, &form, &file, &place).await else {
                return;
            };
            match answer {
                Answer::Part { id: next, received }
                    if place.end < total && received == place.end =>
                {
                    offset = place.end;
                    id = next;
                }
                // The server has less of the file than the part came after: on from there
                Answer::Behind { id: same, received }
                    if same == id && received < offset && resumed < self.upload.params.retries =>
                {
                    resumed += 1;
                    offset = received;
                }
                answer => return self.finish(answer, &follow).await,
            }
        }
    }

    /// The part of `file` at `place`, sent again while it's cut off or finds the server busy, as
    /// long as it may: what the server answered at last, or nothing once the form left the page.
    async fn part_of(
        &self,
        target: &Target,
        form: &FormBody,
        file: &BrowserFile,
        place: &Place<'_>,
    ) -> Option<Answer> {
        let params = &self.upload.params;
        let last = place.end == place.total;
        let mut cut_off = 0;
        let mut busy = 0;
        let mut busy_since = None;

        loop {
            let part = form
                .clone()
                .file_slice(&target.file_field, file, place.offset..place.end);
            let answer = self.part(&target.action, part, Some(place)).await;
            if self.abandoned() {
                return None;
            }

            let answer = match answer {
                // The server may have taken the file, and would take it again
                Answer::Lost if last && self.whole_gone() => Answer::Unanswered,
                Answer::Late if last => Answer::Unanswered,
                // Sent again: the time before may have made the file whole
                Answer::Gone if last && cut_off + busy > 0 => Answer::Unanswered,
                answer => answer,
            };
            let delay = match answer {
                Answer::Lost | Answer::Late | Answer::Broken if cut_off < params.retries => {
                    cut_off += 1;
                    self.set(UploadStatus::Retrying { attempt: cut_off });
                    params.retry_delay
                }
                Answer::Busy { retry_after }
                    if busy_since
                        .get_or_insert_with(|| get_driver().now())
                        .elapsed()
                        < u64::from(params.busy_wait) =>
                {
                    busy += 1;
                    self.set(UploadStatus::Waiting { attempt: busy });
                    retry_after
                        .unwrap_or(params.retry_delay)
                        .min(params.busy_wait)
                }
                answer => return Some(answer),
            };

            get_driver().sleep(delay).await;
            if self.abandoned() {
                return None;
            }
        }
    }

    /// One form to `action`, asking for JSON: a part, where `place` says, or the whole form.
    async fn part(&self, action: &str, form: FormBody, place: Option<&Place<'_>>) -> Answer {
        let idle_timeout = Duration::from_millis(u64::from(self.upload.params.idle_timeout));
        let request = RequestBuilder::post(action)
            .set_header("Accept", "application/json")
            .idle_timeout(idle_timeout);
        let request = match place {
            Some(place) => {
                let request = match place.id {
                    "" => request,
                    id => request.set_header(CHUNK_ID, id),
                };
                request
                    .set_header(CHUNK_OFFSET, place.offset.to_string())
                    .set_header(CHUNK_TOTAL, place.total.to_string())
                    .on_upload_progress(self.progress(place))
            }
            None => request,
        };

        let response = request.body_form(form).call().await;
        match response.status() {
            None => Answer::Lost,
            Some(504 | 524) => Answer::Late,
            // The server gave up waiting for the part, which didn't get there whole
            Some(408) => Answer::Broken,
            Some(status) if is_broken(status) => Answer::Broken,
            Some(409) => response
                .into(|_, body| Some(Ok(Answer::behind(body))))
                .unwrap_or(Answer::Refused(409)),
            Some(410) => Answer::Gone,
            Some(423) => response
                .into(|_, body| Some(Ok(Answer::busy(body))))
                .unwrap_or(Answer::Busy { retry_after: None }),
            Some(200) => response
                .into(|_, body| Some(Ok(Answer::of(body))))
                .unwrap_or(Answer::Unexpected),
            Some(status) => Answer::Refused(status),
        }
    }

    /// What tells the status how much of the part at `place` has gone. The last part gone
    /// whole, the server checks the file.
    fn progress(&self, place: &Place<'_>) -> impl Fn(UploadProgress) + 'static {
        let Place {
            offset, end, total, ..
        } = *place;
        let status = self.upload.status.clone();
        let form = self.form.clone();
        move |progress: UploadProgress| {
            if form.strong_count() == 0 {
                return;
            }
            let whole = progress.total > 0 && progress.sent >= progress.total;
            if end == total && whole {
                status.set(UploadStatus::Checking);
            } else {
                let sent = offset + progress.sent.min(end - offset);
                status.set(UploadStatus::Sending { sent, total });
            }
        }
    }

    /// Whether the whole last part has gone, as its progress told.
    fn whole_gone(&self) -> bool {
        transaction(|context| self.upload.status.get(context)) == UploadStatus::Checking
    }

    async fn finish(&self, answer: Answer, follow: &Follow) {
        let status = match answer {
            Answer::Location(location) => {
                follow(location).await;
                UploadStatus::Idle
            }
            Answer::Part { .. } | Answer::Behind { .. } | Answer::Unexpected => {
                UploadStatus::Unexpected
            }
            Answer::Refused(status) => UploadStatus::Refused { status },
            Answer::Lost | Answer::Late | Answer::Broken => UploadStatus::Broken,
            Answer::Busy { .. } => UploadStatus::ServerBusy,
            Answer::Gone => UploadStatus::Expired,
            Answer::Unanswered => UploadStatus::Unanswered,
        };
        self.set(status);
    }

    fn set(&self, status: UploadStatus) {
        self.upload.status.set(status);
    }

    /// Whether the form has left the page, which ends the upload: then the status is back at
    /// idle, for the form shown again with it.
    fn abandoned(&self) -> bool {
        let gone = self.form.strong_count() == 0;
        if gone {
            self.set(UploadStatus::Idle);
        }
        gone
    }
}

/// Where a part belongs in the file, as its headers tell the server.
#[derive(Clone, Copy)]
struct Place<'a> {
    /// Empty in the first part.
    id: &'a str,
    offset: u64,
    end: u64,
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
    /// The server has less of the file than the part came after: `received` bytes
    /// (`409 Conflict`).
    Behind {
        id: String,
        received: u64,
    },
    Refused(u32),
    /// `200` with neither of the above.
    Unexpected,
    /// No answer: cut off on its way, or nothing moved in it for a while.
    Lost,
    /// An answer of a proxy which gave up waiting for the server's: the server got the form.
    Late,
    /// An answer of a proxy without the server, or of the server which gave up waiting for the
    /// part (`408`): it didn't get there whole.
    Broken,
    /// The server is still receiving another part of the file (`423 Locked`): this one goes
    /// again after `retry_after` milliseconds, when the server says.
    Busy {
        retry_after: Option<u32>,
    },
    /// The server has no file under the id (`410 Gone`).
    Gone,
    /// The last part gone whole, late, or finding no file when sent again, with no answer of
    /// the server.
    Unanswered,
}

#[derive(AutoJsJson)]
struct PartAnswer {
    id: String,
    received: u64,
}

/// A refusal of the server with how much of the file it has, in `data` - as
/// `serwus::server::json_error::JsonError` has it.
#[derive(AutoJsJson)]
struct BehindAnswer {
    data: PartAnswer,
}

/// A refusal of the server busy with the file, with after how many seconds to come again.
#[derive(AutoJsJson)]
struct BusyAnswer {
    data: BusyData,
}

#[derive(AutoJsJson)]
struct BusyData {
    retry_after: u32,
}

impl Answer {
    fn of(body: ResponseBody) -> Self {
        if let Ok(redirect) = body.clone().into::<FormRedirect>() {
            return Self::Location(redirect.location);
        }
        match body.into::<PartAnswer>() {
            Ok(PartAnswer { id, received }) => Self::Part { id, received },
            Err(_) => Self::Unexpected,
        }
    }

    /// `409 Conflict`: how much of the file the server has, or a refusal without it.
    fn behind(body: ResponseBody) -> Self {
        match body.into::<BehindAnswer>() {
            Ok(BehindAnswer {
                data: PartAnswer { id, received },
            }) => Self::Behind { id, received },
            Err(_) => Self::Refused(409),
        }
    }

    /// `423 Locked`: after how many milliseconds the part goes again, when the server says.
    fn busy(body: ResponseBody) -> Self {
        let retry_after = body
            .into::<BusyAnswer>()
            .ok()
            .map(|busy| busy.data.retry_after.saturating_mul(1000));
        Self::Busy { retry_after }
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

        assert_eq!(Answer::of(json(JsJson::True)), Answer::Unexpected);
        assert_eq!(
            Answer::of(ResponseBody::Text("<html>".to_string())),
            Answer::Unexpected
        );
    }

    /// A refusal as serwus's `JsonError` has it, with more than the client reads.
    #[derive(AutoJsJson)]
    struct GapRefusal {
        status: u32,
        message: String,
        data: PartAnswer,
    }

    #[derive(AutoJsJson)]
    struct BusyRefusal {
        status: u32,
        message: String,
        data: BusyData,
    }

    #[test]
    fn what_refusals_of_serwus_tell() {
        let gap = GapRefusal {
            status: 409,
            message: "a part after a gap: the server has 4 bytes of 0123456789abcdef".to_string(),
            data: PartAnswer {
                id: "0123456789abcdef".to_string(),
                received: 4,
            },
        };
        assert_eq!(
            Answer::behind(json(gap)),
            Answer::Behind {
                id: "0123456789abcdef".to_string(),
                received: 4
            }
        );
        assert_eq!(
            Answer::behind(ResponseBody::Text("Conflict".to_string())),
            Answer::Refused(409),
            "a 409 of another server isn't one to go on from"
        );

        let busy = BusyRefusal {
            status: 423,
            message: "another part of the file is being received".to_string(),
            data: BusyData { retry_after: 60 },
        };
        assert_eq!(
            Answer::busy(json(busy)),
            Answer::Busy {
                retry_after: Some(60_000)
            }
        );
        assert_eq!(
            Answer::busy(ResponseBody::Text(String::new())),
            Answer::Busy { retry_after: None },
            "busy without saying for how long"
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
        assert_eq!(percent(0, 0), 0, "an empty file doesn't divide by zero");
        assert_eq!(UploadStatus::Idle.message(), "");
    }

    #[test]
    fn amounts_in_the_unit_of_the_total() {
        let amounts = |sent, total| {
            let (sent, total) = amounts(sent, total);
            format!("{sent} of {total}")
        };
        assert_eq!(
            amounts(1024 * 1024 - 1, 1024 * 1024),
            "1023 KB of 1024 KB",
            "the same unit, both rounded down"
        );
        assert_eq!(amounts(4 * 1024 * 1024 - 1, 40 << 20), "3 MB of 40 MB");
        assert_eq!(amounts(1500, 30_000), "1 KB of 29 KB");
        assert_eq!(amounts(500, 9000), "500 B of 9000 B");
    }

    #[test]
    fn busy_while_the_form_goes() {
        assert!(UploadStatus::Submitting.busy());
        assert!(UploadStatus::Sending { sent: 0, total: 1 }.busy());
        assert!(UploadStatus::Retrying { attempt: 1 }.busy());
        assert!(UploadStatus::Waiting { attempt: 1 }.busy());
        assert!(UploadStatus::Checking.busy());
        for done in [
            UploadStatus::Idle,
            UploadStatus::Refused { status: 413 },
            UploadStatus::Unexpected,
            UploadStatus::Broken,
            UploadStatus::ServerBusy,
            UploadStatus::Expired,
            UploadStatus::Unanswered,
        ] {
            assert!(!done.busy(), "{done:?}");
        }
    }
}
