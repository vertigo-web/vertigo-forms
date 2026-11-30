use std::rc::Rc;

use vertigo::{DomNode, Value, bind, css, dom};
use vertigo_forms::{Modal, ModalParams, RenderModalContent};

pub fn modal() -> DomNode {
    let cat = Value::new(false);
    let show_cat = bind!(cat, |_| cat.set(true));
    // A field and a button, so the keyboard has where to go, and a name typed in is gone when
    // the window opens again. The button opens a window over this one
    let cat_content: RenderModalContent = Rc::new(|| {
        let purr = Value::new(false);
        let pet = bind!(purr, |_| purr.set(true));
        let purr_content: RenderModalContent = Rc::new(|| dom! { <p>"Purr."</p> });
        dom! {
            <div>
                <p>"Clearly not a dog."</p>
                <label>"Name " <input name="name" /></label>
                " "
                <button type="button" on_click={pet}>"Pet"</button>
                <Modal open={purr} title="Purr" content={purr_content} params={} />
            </div>
        }
    });

    // The title changes with the name typed in
    let named = Value::new(false);
    let name = Value::new(String::new());
    let show_named = bind!(named, name, |_| {
        name.set(String::new());
        named.set(true);
    });
    let named_title = name.map(|name| {
        if name.is_empty() {
            "A new cat".to_string()
        } else {
            name
        }
    });
    let named_content: RenderModalContent = Rc::new(move || {
        let on_input = bind!(name, |value: String| name.set(value));
        dom! { <label>"Name " <input name="cat-name" on_input={on_input} /></label> }
    });

    let list = Value::new(false);
    let show_list = bind!(list, |_| list.set(true));
    let list_content: RenderModalContent = Rc::new(|| {
        let cats = (1..=60).map(|number| dom! { <li>"Cat " {number}</li> });
        dom! { <ol>{..cats}</ol> }
    });
    let wide = ModalParams {
        window_css: css! {"
            width: 100%;
            height: 100%;
            background-color: ivory;
        "},
        close_label: "Close the list".to_string(),
        ..Default::default()
    };

    dom! {
        <div>
            <p>
                <button type="button" on_click={show_cat}>"Show the cat"</button>
                " "
                <button type="button" on_click={show_list}>"Show all the cats"</button>
                " "
                <button type="button" on_click={show_named}>"Name a cat"</button>
            </p>
            <Modal open={cat} title="The cat" content={cat_content} params={} />
            <Modal open={list} title="All the cats" content={list_content} params={wide} w:id="cats" />
            <Modal open={named} title={named_title} content={named_content} params={} />
        </div>
    }
}
