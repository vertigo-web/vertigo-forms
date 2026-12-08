use vertigo::{DomNode, Value, dom, dom_element};
use vertigo_forms::{ChunkedUpload, ChunkedUploadParams};

/// Where the forms of the story go. The storybook served by its e2e tests receives the parts
/// there and answers the last one with an address carrying the size of the file and the sum of
/// its bytes; `?flaky=true` cuts off the second request once, `?busy=true` answers it with
/// `409 Conflict` once, `?max=1000` takes files of at most 1000 bytes. `vertigo serve` and `vertigo watch` don't, so there an upload fails.
const ACTION: &str = "/story/upload";

pub fn chunked_upload() -> DomNode {
    let answer = Value::new(String::new());

    let forms = [
        ("A file in parts of 128 KB", ACTION.to_string()),
        (
            "The second part cut off once on its way",
            format!("{ACTION}?flaky=true"),
        ),
        (
            "The second part finding the server busy once",
            format!("{ACTION}?busy=true"),
        ),
        ("Files of at most 1000 bytes", format!("{ACTION}?max=1000")),
    ]
    .map(|(title, action)| form(title, action, &answer));

    dom! {
        <div>
            <p>
                "A plain form with a file, which the browser posts whole without JavaScript. "
                "The app sends the file in parts instead, its content never going through the "
                "wasm, and shows how it goes."
            </p>
            {..forms}
            <p>"The server answered: " {answer}</p>
        </div>
    }
}

fn form(title: &'static str, action: String, answer: &Value<String>) -> DomNode {
    let input = dom_element! { <input type="file" name="file" /> };
    let params = ChunkedUploadParams {
        chunk_size: 128 * 1024,
        retry_delay: 100,
        ..Default::default()
    };
    let upload = ChunkedUpload::new(params);
    let on_submit = upload.handler(action.clone(), input.get_ref(), "file", Vec::new, {
        let answer = answer.clone();
        move |location| {
            let answer = answer.clone();
            async move { answer.set(location) }
        }
    });

    dom! {
        <form method="post" action={action} enctype="multipart/form-data" on_submit={on_submit}>
            <h4>{title}</h4>
            {input}
            <button type="submit" disabled={upload.disabled()}>"Upload"</button>
            {upload.view()}
        </form>
    }
}
