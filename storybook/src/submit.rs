use vertigo::{AutoJsJson, DomNode, Value, dom, dom_element, to_json, transaction};
use vertigo_forms::{Checks, DateTimeInputs, DateTimeParams, Submit, field_checked, field_text};

/// Where the message goes. The storybook served by its e2e tests answers there, after half
/// a second, with an address carrying the fields it got: as JSON to the app, as a redirect to
/// the browser. `vertigo serve` and `vertigo watch` don't, so there sending ends in a failure.
const ACTION: &str = "/story/submit";

/// Where the note goes, and the server refuses it. The storybook served by its e2e tests
/// answers there with `422` and the reason as text. `vertigo serve` and `vertigo watch` answer
/// with the page, so there the reason is that the answer isn't JSON.
const REFUSED: &str = "/story/refuse";

#[derive(AutoJsJson)]
struct NoteForm {
    note: String,
}

#[derive(AutoJsJson)]
struct MessageForm {
    text: String,
    urgent: bool,
    when_date: String,
    when_time: String,
    to: Vec<u32>,
}

pub fn submit() -> DomNode {
    let answers = Value::new(0);
    let location = Value::new(String::new());

    let text = dom_element! { <input name="text" value="Hello" /> };
    let urgent = dom_element! { <input type="checkbox" name="urgent" value="true" /> };
    let when = DateTimeInputs::new("when", "2026-12-24T18:30", &DateTimeParams::default());

    let checks = Checks::default();
    let people = [(1, "Ann"), (2, "Bob"), (3, "Cid")].map(|(id, name)| {
        let field = dom_element! { <input type="checkbox" name="to" value={id.to_string()} /> };
        let field = checks.field(id, field, id == 1);
        dom! { <label>{field}" " {name}</label> }
    });
    let toggle_all = {
        let checks = checks.clone();
        move |_| checks.toggle_all()
    };

    let fields = {
        let (text, urgent, when) = (text.get_ref(), urgent.get_ref(), when.refs());
        move || {
            Some(to_json(MessageForm {
                text: field_text(&text),
                urgent: field_checked(&urgent),
                when_date: when.date(),
                when_time: when.time(),
                to: checks.checked(),
            }))
        }
    };
    let follow = {
        let (answers, location) = (answers.clone(), location.clone());
        move |answered: String| {
            let (answers, location) = (answers.clone(), location.clone());
            async move {
                let count = transaction(|context| answers.get(context));
                answers.set(count + 1);
                location.set(answered);
            }
        }
    };

    let submit = Submit::new();
    let on_submit = submit.handler(ACTION, fields, follow);
    let failure = submit.failure(|| dom! { <p role="alert">"Not sent, try again"</p> });

    dom! {
        <div>
            <p>
                "A plain form, which the browser posts without JavaScript. The app sends it "
                "itself, without loading the page anew, and shows where the server would "
                "redirect a browser."
            </p>
            <form method="post" action={ACTION} on_submit={on_submit}>
                <p><label>"Text: " {text}</label></p>
                <p><label>{urgent}" Urgent"</label></p>
                <p>"When: " {when.render(|field| field)}</p>
                <p>"To: " {..people}</p>
                <p>
                    <button type="button" on_click={toggle_all}>"Select all"</button>
                    " "
                    <button type="submit" disabled={submit.disabled()}>"Send"</button>
                </p>
                {failure}
            </form>
            <p>"Answers: " {answers}</p>
            <p>"The server answered: " {location}</p>
            <h4>"The server refuses"</h4>
            {refused_form()}
        </div>
    }
}

fn refused_form() -> DomNode {
    let note = dom_element! { <input name="note" value="Lost" /> };
    let fields = {
        let note = note.get_ref();
        move || {
            Some(to_json(NoteForm {
                note: field_text(&note),
            }))
        }
    };

    let submit = Submit::new();
    let on_submit = submit.handler(REFUSED, fields, |_| async {});
    let failure = submit.failure(|| dom! { <p role="alert">"Not sent, try again"</p> });
    let reason = submit
        .error()
        .render_value_option(|error| error.map(|error| dom! { <p>"Why: " {error}</p> }));

    dom! {
        <form method="post" action={REFUSED} on_submit={on_submit}>
            <p><label>"Note: " {note}</label></p>
            <button type="submit" disabled={submit.disabled()}>"Send the note"</button>
            {failure}
            {reason}
        </form>
    }
}
