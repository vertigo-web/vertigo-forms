use vertigo::{DomNode, Value, css, dom, dom_element, get_driver, transaction};
use vertigo_forms::{Suggest, SuggestParams};

const FRUITS: [&str; 8] = [
    "apple",
    "apricot",
    "avocado",
    "banana",
    "blackberry",
    "blueberry",
    "cherry",
    "kiwi",
];

/// Fruits starting with `query`, after a while, as from a server.
async fn fruits(query: String) -> Option<Vec<String>> {
    get_driver().sleep(100).await;
    let query = query.to_lowercase();
    Some(
        FRUITS
            .iter()
            .filter(|fruit| fruit.starts_with(&query))
            .map(|fruit| fruit.to_string())
            .collect(),
    )
}

pub fn suggest() -> DomNode {
    dom! {
        <div>
            <p>
                "Type the beginning of a fruit: the list comes a while after the last key, "
                "and the arrows, Enter, Escape and the mouse choose from it."
            </p>
            {one_fruit()}
            {several_fruits()}
        </div>
    }
}

fn one_fruit() -> DomNode {
    let event = Value::new(String::new());

    let fruit = Suggest::new(SuggestParams::default(), fruits)
        .on_pick({
            let event = event.clone();
            move |field, fruit: String| {
                event.set(format!("Picked: {fruit}"));
                field.query().set(fruit);
            }
        })
        .on_enter({
            let event = event.clone();
            move |_, text| {
                event.set(format!("Entered: {text}"));
                true
            }
        })
        .on_leave({
            let event = event.clone();
            move |field| event.set(format!("Left with: {}", field.text()))
        });

    let input = fruit.input(dom_element! { <input type="text" name="fruit" title="Fruit" /> });
    let list = fruit.list(|fruit| dom! { <span>{fruit}</span> });

    dom! {
        <div>
            <h4>"Fruit"</h4>
            <div css={css! {"position: relative; width: 300px;"}}>
                {input}
                {list}
            </div>
            <p>"Last: " {event}</p>
        </div>
    }
}

/// Fruits chosen one after another, each gone from the list; Enter or a comma adds a fruit
/// typed whole.
fn several_fruits() -> DomNode {
    let chosen = Value::<Vec<String>>::default();

    let params = SuggestParams {
        list_id: "several-fruits".to_string(),
        enter_keys: vec!["Enter".to_string(), ",".to_string()],
        ..SuggestParams::default()
    };
    // without the fruits chosen already
    let source = {
        let chosen = chosen.clone();
        move |query: String| {
            let chosen = chosen.clone();
            async move {
                let found = fruits(query).await?;
                let chosen = transaction(|context| chosen.get(context));
                Some(
                    found
                        .into_iter()
                        .filter(|fruit| !chosen.contains(fruit))
                        .collect(),
                )
            }
        }
    };
    let fruit = Suggest::new(params, source)
        .on_pick({
            let chosen = chosen.clone();
            move |field, fruit: String| {
                chosen.change(|chosen| chosen.push(fruit));
                field.query().set(String::new());
            }
        })
        .on_enter({
            let chosen = chosen.clone();
            move |field, text| {
                let text = text.trim().to_lowercase();
                let known = FRUITS.contains(&text.as_str());
                let new = !transaction(|context| chosen.get(context)).contains(&text);
                if known && new {
                    chosen.change(|chosen| chosen.push(text));
                    field.query().set(String::new());
                }
                true
            }
        });

    let input = fruit.input(dom_element! {
        <input type="text" name="fruits" title="Several fruits" />
    });
    let list = fruit.list(|fruit| dom! { <span>{fruit}</span> });
    let shown = chosen.map(|chosen| chosen.join(", "));

    dom! {
        <div>
            <h4>"Several fruits"</h4>
            <div css={css! {"position: relative; width: 300px;"}}>
                {input}
                {list}
            </div>
            <p>"Chosen: " {shown}</p>
        </div>
    }
}
