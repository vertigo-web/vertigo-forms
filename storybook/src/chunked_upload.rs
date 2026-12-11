use vertigo::{DomNode, Value, dom, dom_element, get_driver};
use vertigo_forms::{ChunkedUpload, ChunkedUploadParams};

/// Where the forms of the story go. The storybook served by its e2e tests receives the parts
/// there and answers the last one with an address carrying the size of the file, the sum of its
/// bytes and how many requests it came in. Once in a suite, `?flaky=true` cuts off the second
/// request, `?busy=true` answers it and the next three as the server still receiving another
/// part (`423 Locked`, to come again after a second), `?stall=true` keeps it waiting for
/// 3 seconds, and gives it up then, `?gap=true` cuts the file back to nothing before the third
/// request, as a server losing what it had, and `?expired=true` removes it before the second;
/// `?late=true` and `?lost=true` answer the whole file with `504 Gateway Timeout` and
/// `502 Bad Gateway`, as a proxy giving up waiting for the server or losing it. `?slow=true`
/// answers each request half a second late, `?max=1000` takes files of at most 1000 bytes.
/// `vertigo serve` and `vertigo watch` don't, so there an upload fails.
const ACTION: &str = "/story/upload";

/// What the forms of the story do with the answer to the last part.
#[derive(Clone, Copy)]
enum Follow {
    /// Show it, and count it.
    Show,
    /// Go to it, as a browser after a redirect.
    Go,
}

pub fn chunked_upload() -> DomNode {
    let answer = Value::new(String::new());
    let answers = Value::new(0u32);

    let params = ChunkedUploadParams {
        chunk_size: 128 * 1024,
        retry_delay: 100,
        ..Default::default()
    };
    // Trying again after a second, so that it shows
    let patient = ChunkedUploadParams {
        retry_delay: 1000,
        ..params.clone()
    };
    let forms = [
        ("A file in parts of 128 KB", "", &params, Follow::Show),
        (
            "The second part cut off once on its way",
            "?flaky=true",
            &patient,
            Follow::Show,
        ),
        // Coming again after as long as the server says, a second
        (
            "The second part finding the server busy four times",
            "?busy=true",
            &params,
            Follow::Show,
        ),
        (
            "The second part stalling once, given up after a second",
            "?stall=true",
            &ChunkedUploadParams {
                idle_timeout: 1000,
                ..patient.clone()
            },
            Follow::Show,
        ),
        (
            "The server losing what it had of the file before the third part",
            "?gap=true",
            &params,
            Follow::Show,
        ),
        (
            "The file gone from the server before the second part",
            "?expired=true",
            &params,
            Follow::Show,
        ),
        (
            "The last part answered by a proxy giving up waiting for the server",
            "?late=true",
            &params,
            Follow::Show,
        ),
        (
            "The last part answered by a proxy losing the server, which took the file",
            "?lost=true",
            &params,
            Follow::Show,
        ),
        (
            "Files of at most 1000 bytes",
            "?max=1000",
            &params,
            Follow::Show,
        ),
        (
            "Each part half a second late, the answer followed to its address",
            "?slow=true",
            &params,
            Follow::Go,
        ),
    ]
    .map(|(title, query, params, follow)| {
        let action = format!("{ACTION}{query}");
        form(title, action, params.clone(), follow, &answer, &answers)
    });

    dom! {
        <div>
            <p>
                "A plain form with a file, which the browser posts whole without JavaScript. "
                "The app sends the file in parts instead, its content never going through the "
                "wasm, and shows how it goes."
            </p>
            {..forms}
            <p>"The server answered: " {answer}</p>
            <p>"Answers: " {answers}</p>
        </div>
    }
}

fn form(
    title: &'static str,
    action: String,
    params: ChunkedUploadParams,
    follow: Follow,
    answer: &Value<String>,
    answers: &Value<u32>,
) -> DomNode {
    let input = dom_element! { <input type="file" name="file" /> };
    let upload = ChunkedUpload::new(params);
    let on_submit = upload.handler(action.clone(), input.get_ref(), "file", Vec::new, {
        let (answer, answers) = (answer.clone(), answers.clone());
        move |location: String| {
            let (answer, answers) = (answer.clone(), answers.clone());
            async move {
                match follow {
                    Follow::Show => {
                        answers.change(|answers| *answers += 1);
                        answer.set(location);
                    }
                    Follow::Go => get_driver().history_push(&location),
                }
            }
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
