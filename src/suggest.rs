use std::{
    cell::{Cell, RefCell},
    future::Future,
    pin::Pin,
    rc::Rc,
};

use vertigo::{
    Computed, Context, Css, DomElement, DomElementRef, DomNode, KeyboardEvent, Value, css,
    dom_element, get_driver, js, transaction,
};

use crate::field_text;

/// How [`Suggest`] asks for suggestions and shows them.
#[derive(Clone)]
pub struct SuggestParams {
    /// How many milliseconds after the last key the field asks for suggestions - so that it
    /// doesn't ask for every letter typed fast.
    pub delay: u32,
    /// From how many characters typed, not counting the spaces around, the field asks - at
    /// least one.
    pub min_chars: usize,
    /// The id of the list, which the field names in `aria-controls`; one of its own for each
    /// field on the page. Its items have ids made of it and their positions.
    pub list_id: String,
    /// Keys which choose the highlighted suggestion, or tell [`Suggest::on_enter`] the text
    /// typed - `Enter` by default, f. ex. also `,` for a field of tags.
    pub enter_keys: Vec<String>,
    /// How the list looks: by default under the field, over what is below it - the field and
    /// the list want a container with `position: relative`.
    pub list_css: Css,
    /// A class of the list, f. ex. for a stylesheet of the app.
    pub list_class: Option<String>,
    /// How an item looks, and how the highlighted one, `aria-selected="true"`, looks besides.
    pub item_css: Css,
    pub active_item_css: Css,
}

impl Default for SuggestParams {
    fn default() -> Self {
        Self {
            delay: 150,
            min_chars: 1,
            list_id: "suggestions".to_string(),
            enter_keys: vec!["Enter".to_string()],
            list_css: css! {"
                position: absolute;
                left: 0;
                right: 0;
                z-index: 10;
                margin: 0;
                padding: 0;
                list-style: none;
                max-height: 300px;
                overflow-y: auto;
                background: white;
                border: 1px solid #888;
            "},
            list_class: None,
            item_css: css! {"
                padding: 4px 8px;
                cursor: pointer;
            "},
            active_item_css: css! {"
                background: #ddd;
            "},
        }
    }
}

impl SuggestParams {
    /// For a list styled by a stylesheet of the app, by its class, with none of the CSS here -
    /// the highlighted item has `aria-selected="true"`.
    ///
    /// ```
    /// use vertigo_forms::SuggestParams;
    ///
    /// let params = SuggestParams {
    ///     enter_keys: vec!["Enter".to_string(), ",".to_string()],
    ///     ..SuggestParams::for_stylesheet("tag-suggestions", "suggestions")
    /// };
    /// assert_eq!(params.list_class.as_deref(), Some("suggestions"));
    /// assert!(params.item_css.groups.is_empty());
    /// ```
    pub fn for_stylesheet(list_id: impl Into<String>, list_class: impl Into<String>) -> Self {
        Self {
            list_id: list_id.into(),
            list_css: Css::default(),
            list_class: Some(list_class.into()),
            item_css: Css::default(),
            active_item_css: Css::default(),
            ..Self::default()
        }
    }
}

type Source<T> = Rc<dyn Fn(String) -> Pin<Box<dyn Future<Output = Option<Vec<T>>>>>>;
type Pick<T> = Box<dyn Fn(&Suggest<T>, T)>;
type Enter<T> = Box<dyn Fn(&Suggest<T>, String) -> bool>;
type Hook<T> = Box<dyn Fn(&Suggest<T>)>;

/// A text field with suggestions from a source of the app, f. ex. a server, in a list under it:
/// a combobox. The suggestions are asked for a while after the last key
/// ([`SuggestParams::delay`]), and the answer to an older question than the last one is dropped.
/// A suggestion is chosen with a click, or with the arrows and Enter, and goes to
/// [`Suggest::on_pick`]; Escape and leaving the field close the list.
///
/// The field is the app's `<input>`, given to [`Suggest::input`] with its `name` and the rest,
/// so without JavaScript, or before the app starts, it's a plain field of the form. The list
/// is [`Suggest::list`], with the items rendered by the app.
///
/// ```
/// use vertigo::{dom, dom_element, get_driver};
/// use vertigo_forms::{Suggest, SuggestParams};
///
/// const FRUITS: [&str; 4] = ["apple", "apricot", "banana", "blueberry"];
///
/// let fruit = Suggest::new(SuggestParams::default(), |query: String| async move {
///     // f. ex. `RequestBuilder::get(...)` of the server
///     get_driver().sleep(10).await;
///     Some(FRUITS.iter().filter(|fruit| fruit.starts_with(&query)).map(|f| f.to_string()).collect())
/// })
/// .on_pick(|field, fruit: String| field.query().set(fruit));
///
/// let input = fruit.input(dom_element! { <input type="text" name="fruit" /> });
/// let list = fruit.list(|fruit| dom! { <span>{fruit}</span> });
///
/// dom! {
///     <div css={vertigo::css! {"position: relative;"}}>
///         {input}
///         {list}
///     </div>
/// };
/// ```
pub struct Suggest<T: Clone + PartialEq + 'static> {
    inner: Rc<Inner<T>>,
}

impl<T: Clone + PartialEq + 'static> Clone for Suggest<T> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

struct Inner<T: Clone + PartialEq + 'static> {
    core: Core,
    source: Source<T>,
    /// In an `Rc`, so that reading it doesn't copy the list.
    found: Value<Rc<Vec<T>>>,
    on_pick: RefCell<Option<Pick<T>>>,
    on_enter: RefCell<Option<Enter<T>>>,
    on_type: RefCell<Option<Hook<T>>>,
    on_leave: RefCell<Option<Hook<T>>>,
}

impl<T: Clone + PartialEq + 'static> Suggest<T> {
    /// A field asking `source` for the suggestions of the text typed, trimmed. `None` from it
    /// leaves the list as it is, f. ex. when the server didn't answer.
    pub fn new<F, Fut>(params: SuggestParams, source: F) -> Self
    where
        F: Fn(String) -> Fut + 'static,
        Fut: Future<Output = Option<Vec<T>>> + 'static,
    {
        Self {
            inner: Rc::new(Inner {
                core: Core::new(params),
                source: Rc::new(move |query| Box::pin(source(query))),
                found: Value::default(),
                on_pick: RefCell::new(None),
                on_enter: RefCell::new(None),
                on_type: RefCell::new(None),
                on_leave: RefCell::new(None),
            }),
        }
    }

    /// The text in the field kept in a [`Value`] of the app, f. ex. with the text of the form
    /// at the start - the field starts empty without it. Before [`Suggest::input`].
    ///
    /// A new `Value` is the way to start with some text while rendering, where
    /// [`Value::set`] isn't allowed.
    #[must_use]
    pub fn with_query(self, query: Value<String>) -> Self {
        *self.inner.core.query.borrow_mut() = query;
        self
    }

    /// What a suggestion chosen does, f. ex. puts its text in the field, see [`Suggest::query`].
    /// The list closes before.
    #[must_use]
    pub fn on_pick(self, pick: impl Fn(&Suggest<T>, T) + 'static) -> Self {
        *self.inner.on_pick.borrow_mut() = Some(Box::new(pick));
        self
    }

    /// What an enter key ([`SuggestParams::enter_keys`]) does with no suggestion highlighted,
    /// given the text in the field; `true` when it's done with the key, so that the browser
    /// doesn't send the form. Without it the key does what it does in a plain field.
    #[must_use]
    pub fn on_enter(self, enter: impl Fn(&Suggest<T>, String) -> bool + 'static) -> Self {
        *self.inner.on_enter.borrow_mut() = Some(Box::new(enter));
        self
    }

    /// What typing does besides asking for suggestions, f. ex. forgets what the app knew of the
    /// text before.
    #[must_use]
    pub fn on_type(self, typed: impl Fn(&Suggest<T>) + 'static) -> Self {
        *self.inner.on_type.borrow_mut() = Some(Box::new(typed));
        self
    }

    /// What leaving the field does besides closing the list, f. ex. checks the text typed.
    #[must_use]
    pub fn on_leave(self, leave: impl Fn(&Suggest<T>) + 'static) -> Self {
        *self.inner.on_leave.borrow_mut() = Some(Box::new(leave));
        self
    }

    /// The text in the field. Setting it changes the field, without asking for suggestions.
    pub fn query(&self) -> Value<String> {
        self.inner.core.query()
    }

    /// The text in the field now - also typed before the app started, see [`field_text`].
    pub fn text(&self) -> String {
        self.inner.core.text()
    }

    /// The suggestions the list shows now.
    pub fn suggestions(&self, context: &Context) -> Rc<Vec<T>> {
        self.inner.found.get(context)
    }

    /// The highlighted suggestion, by its position on the list.
    pub fn active(&self) -> Computed<Option<usize>> {
        self.inner.core.active.to_computed()
    }

    /// The focus to the field, f. ex. after a button beside it.
    pub fn focus(&self) {
        self.inner.core.focus();
    }

    /// Closes the list, and drops the answer to the question asked last.
    pub fn close(&self) {
        self.inner.core.close();
        self.inner.found.set(Rc::default());
    }

    /// `field`, an `<input>` of the app with its name and the rest, as the field of this: its
    /// text follows [`Suggest::query`], and it asks for suggestions as it's typed in.
    pub fn input(&self, field: DomElement) -> DomElement {
        let expanded = Computed::from({
            let suggest = self.clone();
            move |context| suggest.suggestions(context).is_empty()
        });
        self.inner
            .core
            .combobox(field, expanded)
            .on_input({
                let suggest = self.clone();
                move |text: String| suggest.typed(text)
            })
            .on_key_down({
                let suggest = self.clone();
                move |event: KeyboardEvent| suggest.key(&event)
            })
            .on_blur({
                let suggest = self.clone();
                move || {
                    suggest.close();
                    suggest.hook(&suggest.inner.on_leave);
                }
            })
    }

    /// The list of the suggestions, each rendered by `item` - nothing while there are none.
    pub fn list(&self, item: impl Fn(&T) -> DomNode + 'static) -> DomNode {
        let shown = Computed::from({
            let suggest = self.clone();
            move |context| {
                (
                    suggest.suggestions(context),
                    suggest.inner.core.active.get(context),
                )
            }
        });
        let suggest = self.clone();
        shown.render_value_option(move |(list, active)| {
            if list.is_empty() {
                return None;
            }
            let core = &suggest.inner.core;
            let items = list.iter().cloned().enumerate().map(|(index, entry)| {
                let content = item(&entry);
                // On the press, not the click: the field doesn't lose the focus, so the list
                // doesn't close before the choice gets through
                let pick = {
                    let suggest = suggest.clone();
                    move || {
                        suggest.pick(entry.clone());
                        true
                    }
                };
                core.item(index, Some(index) == active, content)
                    .on_mouse_down(pick)
                    .into()
            });
            Some(core.listbox(items.collect()))
        })
    }

    fn typed(&self, text: String) {
        let question = self.inner.core.typed(text);
        self.hook(&self.inner.on_type);
        let Some((text, generation)) = question else {
            self.inner.found.set(Rc::default());
            return;
        };
        let suggest = self.clone();
        get_driver().spawn(async move {
            let core = &suggest.inner.core;
            if !core.waited(generation).await {
                return;
            }
            let found = (suggest.inner.source)(text).await;
            if core.is_last(generation)
                && let Some(found) = found
            {
                suggest.inner.found.set(Rc::new(found));
            }
        });
    }

    /// A key in the field; `true` - the browser does nothing more with it.
    fn key(&self, event: &KeyboardEvent) -> bool {
        let count = transaction(|context| self.inner.found.get(context).len());
        match self.inner.core.key(event, count) {
            Key::Done(done) => done,
            Key::Enter => self.enter(),
            Key::Close => {
                self.close();
                count > 0
            }
        }
    }

    /// An enter key: the highlighted suggestion, and without it the text typed to
    /// [`Suggest::on_enter`].
    fn enter(&self) -> bool {
        let core = &self.inner.core;
        let highlighted = transaction(|context| {
            let index = core.active.get(context)?;
            self.inner.found.get(context).get(index).cloned()
        });
        if let Some(entry) = highlighted {
            self.pick(entry);
            return true;
        }
        // the app's callbacks don't change after the builder, so it's borrowed while they run
        match self.inner.on_enter.borrow().as_ref() {
            Some(enter) => enter(self, core.text()),
            None => false,
        }
    }

    fn pick(&self, entry: T) {
        self.close();
        if let Some(pick) = self.inner.on_pick.borrow().as_ref() {
            pick(self, entry);
        }
    }

    fn hook(&self, hook: &RefCell<Option<Hook<T>>>) {
        if let Some(hook) = hook.borrow().as_ref() {
            hook(self);
        }
    }
}

/// What a key in the field does.
enum Key {
    /// Done with it; `true` - the browser does nothing more with it.
    Done(bool),
    Enter,
    Close,
}

/// The field, whatever the suggestions are - its code is in the app once, not for each type
/// of them.
struct Core {
    params: SuggestParams,
    query: RefCell<Value<String>>,
    active: Value<Option<usize>>,
    /// The number of the last question - the answer to an older one is dropped.
    generation: Cell<u64>,
    field: RefCell<Option<DomElementRef>>,
}

impl Core {
    fn new(params: SuggestParams) -> Self {
        Self {
            params,
            query: RefCell::new(Value::default()),
            active: Value::default(),
            generation: Cell::new(0),
            field: RefCell::new(None),
        }
    }

    fn query(&self) -> Value<String> {
        self.query.borrow().clone()
    }

    fn field(&self) -> Option<DomElementRef> {
        self.field.borrow().clone()
    }

    fn text(&self) -> String {
        match self.field() {
            Some(field) => field_text(&field),
            None => transaction(|context| self.query().get(context)),
        }
    }

    fn focus(&self) {
        if let Some(field) = self.field() {
            js! { #field.focus() };
        }
    }

    /// The list closed: nothing highlighted, and no answer to the question asked last.
    fn close(&self) {
        self.next_generation();
        self.active.set(None);
    }

    fn next_generation(&self) -> u64 {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        generation
    }

    fn is_last(&self, generation: u64) -> bool {
        self.generation.get() == generation
    }

    /// The field as a combobox; `empty` - whether the list has nothing to show.
    fn combobox(&self, field: DomElement, empty: Computed<bool>) -> DomElement {
        let list_id = &self.params.list_id;
        let active = self.active.map({
            let list_id = list_id.clone();
            move |active| active.map(|index| item_id(&list_id, index))
        });
        let field = field
            .attr("value", self.query().to_computed())
            .attr("role", "combobox")
            .attr("autocomplete", "off")
            .attr("aria-autocomplete", "list")
            .attr("aria-controls", list_id.clone())
            .attr("aria-expanded", empty.map(|empty| (!empty).to_string()))
            .attr("aria-activedescendant", active);
        *self.field.borrow_mut() = Some(field.get_ref());
        field
    }

    /// The text typed: the question to ask about, with its number, if it's long enough.
    fn typed(&self, text: String) -> Option<(String, u64)> {
        self.query().set(text.clone());
        self.active.set(None);
        let generation = self.next_generation();
        let text = text.trim();
        (text.chars().count() >= self.params.min_chars.max(1))
            .then(|| (text.to_string(), generation))
    }

    /// After [`SuggestParams::delay`]: whether `generation` is still the last question.
    async fn waited(&self, generation: u64) -> bool {
        get_driver().sleep(self.params.delay).await;
        self.is_last(generation)
    }

    fn key(&self, event: &KeyboardEvent, count: usize) -> Key {
        if event.alt_key || event.ctrl_key || event.meta_key {
            return Key::Done(false);
        }
        if self.params.enter_keys.contains(&event.key) {
            return Key::Enter;
        }
        match event.key.as_str() {
            "ArrowDown" => Key::Done(self.step(count, true)),
            "ArrowUp" => Key::Done(self.step(count, false)),
            "Escape" => Key::Close,
            _ => Key::Done(false),
        }
    }

    /// An arrow: the next or the previous suggestion, from the last to the first.
    fn step(&self, count: usize, forward: bool) -> bool {
        if count == 0 {
            return false;
        }
        let active = transaction(|context| self.active.get(context));
        self.active.set(Some(match (active, forward) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(index), true) => (index + 1) % count,
            (Some(index), false) => (index + count - 1) % count,
        }));
        true
    }

    fn item(&self, index: usize, selected: bool, content: DomNode) -> DomElement {
        let params = &self.params;
        let css = match selected {
            true => params.item_css.clone() + params.active_item_css.clone(),
            false => params.item_css.clone(),
        };
        dom_element! {
            <li
                {css}
                id={item_id(&params.list_id, index)}
                role="option"
                aria-selected={selected.to_string()}
            >
                {content}
            </li>
        }
    }

    fn listbox(&self, items: Vec<DomNode>) -> DomNode {
        let params = &self.params;
        let list_css = params.list_css.clone();
        let list = dom_element! {
            <ul css={list_css} id={&params.list_id} role="listbox">
                {..items}
            </ul>
        };
        match &params.list_class {
            Some(class) => list.attr("class", class.clone()).into(),
            None => list.into(),
        }
    }
}

fn item_id(list_id: &str, index: usize) -> String {
    format!("{list_id}-{index}")
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// A field of fruits, with what was picked and entered.
    fn fruits() -> (Suggest<String>, Rc<RefCell<Vec<String>>>) {
        let events = Rc::new(RefCell::new(Vec::new()));
        let suggest = Suggest::new(SuggestParams::default(), |_: String| async { None })
            .on_pick({
                let events = events.clone();
                move |field, fruit: String| {
                    events.borrow_mut().push(format!("picked {fruit}"));
                    field.query().set(fruit);
                }
            })
            .on_enter({
                let events = events.clone();
                move |_, text| {
                    events.borrow_mut().push(format!("entered {text}"));
                    true
                }
            });
        (suggest, events)
    }

    fn key(name: &str) -> KeyboardEvent {
        KeyboardEvent {
            key: name.to_string(),
            code: name.to_string(),
            alt_key: false,
            ctrl_key: false,
            shift_key: false,
            meta_key: false,
            repeat: false,
            is_composing: false,
        }
    }

    fn found(suggest: &Suggest<String>, list: &[&str]) {
        suggest.inner.found.set(Rc::new(
            list.iter().map(|fruit| fruit.to_string()).collect(),
        ));
    }

    #[test]
    fn arrows_go_around_and_enter_picks() {
        let (suggest, events) = fruits();
        found(&suggest, &["apple", "apricot", "avocado"]);

        assert!(suggest.key(&key("ArrowUp")));
        assert_eq!(
            transaction(|context| suggest.inner.core.active.get(context)),
            Some(2)
        );
        assert!(suggest.key(&key("ArrowDown")));
        assert!(suggest.key(&key("ArrowDown")));
        assert_eq!(
            transaction(|context| suggest.inner.core.active.get(context)),
            Some(1)
        );

        assert!(suggest.key(&key("Enter")));
        assert_eq!(*events.borrow(), ["picked apricot"]);
        assert_eq!(
            transaction(|context| suggest.query().get(context)),
            "apricot"
        );
        assert!(
            transaction(|context| suggest.suggestions(context)).is_empty(),
            "list closed"
        );
    }

    #[test]
    fn enter_without_a_highlight_goes_to_the_app() {
        let (suggest, events) = fruits();
        suggest.query().set("kiwi".to_string());
        found(&suggest, &["kiwano"]);

        assert!(suggest.key(&key("Enter")));
        assert_eq!(*events.borrow(), ["entered kiwi"]);
    }

    #[test]
    fn arrows_and_escape_with_no_list_are_the_browsers() {
        let (suggest, _) = fruits();
        assert!(!suggest.key(&key("ArrowDown")));
        assert!(!suggest.key(&key("Escape")));

        found(&suggest, &["apple"]);
        assert!(suggest.key(&key("Escape")));
        assert!(transaction(|context| suggest.suggestions(context)).is_empty());
    }

    #[test]
    fn other_enter_keys_and_modifiers() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let params = SuggestParams {
            enter_keys: vec!["Enter".to_string(), ",".to_string()],
            ..SuggestParams::default()
        };
        let suggest = Suggest::new(params, |_: String| async { None::<Vec<String>> }).on_enter({
            let events = events.clone();
            move |_, text| {
                events.borrow_mut().push(text);
                true
            }
        });
        suggest.query().set("tag".to_string());

        assert!(suggest.key(&key(",")));
        let mut with_ctrl = key("Enter");
        with_ctrl.ctrl_key = true;
        assert!(!suggest.key(&with_ctrl), "Ctrl+Enter is the browser's");
        assert_eq!(*events.borrow(), ["tag"]);
    }

    #[test]
    fn the_text_is_in_the_value_of_the_app() {
        let text = Value::new("apple".to_string());
        let (suggest, _) = fruits();
        let suggest = suggest.with_query(text.clone());
        assert_eq!(suggest.text(), "apple");

        found(&suggest, &["apricot"]);
        assert!(suggest.key(&key("ArrowDown")));
        assert!(suggest.key(&key("Enter")));
        assert_eq!(transaction(|context| text.get(context)), "apricot");
    }
}
