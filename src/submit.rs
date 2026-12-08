use std::{future::Future, pin::Pin, rc::Rc};

use vertigo::{
    AutoJsJson, Computed, DomElementRef, DomNode, JsJson, RequestBuilder, ResponseBody, Value,
    get_driver, js, transaction,
};

/// What the server answers a form sent by the app ([`Submit`], [`submit_form`]): the address
/// it would redirect a browser to after a plain `POST` of the same form.
///
/// As JSON: `{"location": "/thanks?id=7"}`. On the server, serwus has its counterpart:
/// `serwus::server::form::form_redirect` answers a browser with a redirect, and an app with this.
#[derive(Clone, Debug, PartialEq, Eq, AutoJsJson)]
pub struct FormRedirect {
    pub location: String,
}

/// Sends a form to `action` with `POST`: its `fields` as JSON (`None` for a form without fields,
/// f. ex. a single button), with `Accept: application/json`, so that the server answers with
/// [`FormRedirect`] where it would redirect a browser.
///
/// Fails when the server can't be reached, and when it answers anything but `200 OK` with
/// a [`FormRedirect`]: with the text of the answer when the server tells in one what's wrong,
/// f. ex. with a field.
///
/// [`Submit`] does it with a disabled button and a message on failure. Alone it fits a form
/// sent in the background, f. ex. a setting saved as soon as it's changed:
/// ```no_run
/// use vertigo::{AutoJsJson, to_json};
/// use vertigo_forms::submit_form;
///
/// #[derive(AutoJsJson)]
/// struct ThemeForm {
///     dark: bool,
/// }
///
/// async fn save_theme(dark: bool) {
///     let fields = to_json(ThemeForm { dark });
///     if let Err(error) = submit_form("/settings/theme", Some(fields)).await {
///         vertigo::log::error!("theme not saved: {error}");
///     }
/// }
/// ```
pub async fn submit_form(action: &str, fields: Option<JsJson>) -> Result<FormRedirect, String> {
    let request = RequestBuilder::post(action).set_header("Accept", "application/json");
    let request = match fields {
        Some(fields) => request.body_json(fields),
        None => request,
    };
    request
        .call()
        .await
        .into(|status, body| match (status, body) {
            (200, body) => Some(body.into::<FormRedirect>()),
            (_, ResponseBody::Text(text)) if !text.trim().is_empty() => Some(Err(text)),
            // Vertigo's message, with the status
            _ => None,
        })
}

/// What is in the field now: the text of an `<input>` or a `<textarea>`, the value of
/// a `<select>`. Also what was typed before the app started on a page rendered by the server,
/// which an `on_input` of the field never got.
pub fn field_text(field: &DomElementRef) -> String {
    match js! { #field.value } {
        JsJson::String(text) => text,
        _ => String::new(),
    }
}

/// Whether the checkbox or the radio button is checked now, also when it was clicked before
/// the app started on a page rendered by the server.
pub fn field_checked(field: &DomElementRef) -> bool {
    matches!(js! { #field.checked }, JsJson::True)
}

/// A plain `<form method="post">`, sent by the app instead of the browser, so that the page
/// isn't loaded anew.
///
/// The form stays a plain one, with its `action` and named fields, so it works before the app
/// starts and without JavaScript at all: the browser posts it, and the server redirects back
/// (`303 See Other`). Once the app runs, [`Submit::handler`] in `on_submit` of the form sends
/// the same fields itself, as JSON ([`submit_form`]), and the server answers with the address
/// instead of redirecting ([`FormRedirect`]). What a browser would do then, load that page
/// anew, is up to the app: f. ex. refresh what the form changed and go to the address in the
/// app.
///
/// While the form is being sent, [`Submit::disabled`] disables its button, and a second submit
/// is ignored, so a double click doesn't send it twice. When it doesn't get through, the fields
/// keep what was typed, [`Submit::failure`] shows a message, f. ex. next to the button, and
/// [`Submit::error`] tells why.
///
/// The fields are given to the handler by a function reading them at the moment of sending,
/// best with [`field_text`] and [`field_checked`], which also see what was typed before the app
/// started.
///
/// ```
/// use vertigo::{dom, dom_element, get_driver, to_json, AutoJsJson};
/// use vertigo_forms::{Submit, field_text};
///
/// #[derive(AutoJsJson)]
/// struct NoteForm {
///     text: String,
/// }
///
/// let text = dom_element! { <input name="text" /> };
/// let text_ref = text.get_ref();
///
/// let submit = Submit::new();
/// let on_submit = submit.handler(
///     "/notes",
///     move || Some(to_json(NoteForm { text: field_text(&text_ref) })),
///     |location| async move { get_driver().history_push(&location) },
/// );
///
/// dom! {
///     <form method="post" action="/notes" {on_submit}>
///         {text}
///         <button type="submit" disabled={submit.disabled()}>"Add"</button>
///         {submit.failure(|| dom! { <p role="alert">"Not sent, try again"</p> })}
///     </form>
/// };
/// ```
#[derive(Clone, Default)]
pub struct Submit {
    state: Value<SubmitState>,
}

/// What a [`Submit`] does with the address from the answer.
type Follow = Rc<dyn Fn(String) -> Pin<Box<dyn Future<Output = ()>>>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum SubmitState {
    #[default]
    Ready,
    /// Waiting for the answer.
    Sending,
    /// Why the form didn't get through: it didn't reach the server, or the answer wasn't
    /// a [`FormRedirect`].
    Failed(String),
}

impl Submit {
    pub fn new() -> Self {
        Self::default()
    }

    /// `on_submit` of the form posted to `action` (the same as its `action` attribute):
    /// `fields` reads its fields at the moment of sending, and `follow` does with the address
    /// from the answer what a browser would do after a redirect.
    ///
    /// The form can be sent again once `follow` has finished.
    pub fn handler<F, Fut>(
        &self,
        action: impl Into<String>,
        fields: impl Fn() -> Option<JsJson> + 'static,
        follow: F,
    ) -> impl Fn() + 'static
    where
        F: Fn(String) -> Fut + 'static,
        Fut: Future<Output = ()> + 'static,
    {
        let follow: Follow = Rc::new(move |location| Box::pin(follow(location)));
        self.thin_handler(action.into(), Box::new(fields), follow)
    }

    /// [`Self::handler`] with the fields and the follow-up as trait objects, so that its code
    /// is in the wasm once, not once for each form of the app.
    fn thin_handler(
        &self,
        action: String,
        fields: Box<dyn Fn() -> Option<JsJson>>,
        follow: Follow,
    ) -> impl Fn() + 'static {
        let state = self.state.clone();
        move || {
            if transaction(|context| state.get(context)) == SubmitState::Sending {
                return;
            }
            state.set(SubmitState::Sending);

            let (state, action, fields, follow) =
                (state.clone(), action.clone(), fields(), follow.clone());
            get_driver().spawn(async move {
                match submit_form(&action, fields).await {
                    Ok(redirect) => {
                        follow(redirect.location).await;
                        state.set(SubmitState::Ready);
                    }
                    Err(error) => state.set(SubmitState::Failed(error)),
                }
            });
        }
    }

    /// Whether the form is being sent: from a submit until the answer is followed.
    pub fn sending(&self) -> Computed<bool> {
        self.state.map(|state| state == SubmitState::Sending)
    }

    /// The `disabled` attribute of the button sending the form: there while it's being sent.
    pub fn disabled(&self) -> Computed<Option<String>> {
        self.state
            .map(|state| (state == SubmitState::Sending).then(|| "disabled".to_string()))
    }

    /// Whether the last sending failed, until the form is sent again.
    pub fn failed(&self) -> Computed<bool> {
        self.state
            .map(|state| matches!(state, SubmitState::Failed(_)))
    }

    /// Why the last sending failed, until the form is sent again: what [`submit_form`] failed
    /// with, f. ex. the server's text telling what's wrong with a field.
    pub fn error(&self) -> Computed<Option<String>> {
        self.state.map(|state| match state {
            SubmitState::Failed(error) => Some(error),
            SubmitState::Ready | SubmitState::Sending => None,
        })
    }

    /// What `message` renders, while the last sending failed.
    pub fn failure(&self, message: impl Fn() -> DomNode + 'static) -> DomNode {
        self.state.render_value_option(move |state| {
            matches!(state, SubmitState::Failed(_)).then(&message)
        })
    }
}
