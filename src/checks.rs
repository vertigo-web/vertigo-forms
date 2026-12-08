use std::{cell::RefCell, rc::Rc};

use vertigo::{DomElement, Value, transaction};

/// Checkboxes of the items of a list, to do something with the checked ones, f. ex. delete
/// them, and to check them all at once.
///
/// Each checkbox ([`Checks::field`]) stays a plain `<input type="checkbox">` with its `name`
/// and `value`, so a form with them works without JavaScript. Its state is kept in a `Value`,
/// which its `checked` attribute follows and a click writes back to, so [`Checks::toggle_all`]
/// only changes values, and [`Checks::checked`] tells which are checked from them.
///
/// The checkboxes are gathered as the list is rendered, so a list rendered anew needs new
/// `Checks`.
///
/// ```
/// use vertigo::{dom, dom_element};
/// use vertigo_forms::Checks;
///
/// let checks = Checks::default();
/// let items = [(1, "Ala"), (2, "Ola")].map(|(id, name)| {
///     let field = dom_element! { <input type="checkbox" name="id" value={id.to_string()} /> };
///     let field = checks.field(id, field, false);
///     dom! { <li><label>{field}{name}</label></li> }
/// });
///
/// let toggle_all = {
///     let checks = checks.clone();
///     move |_| checks.toggle_all()
/// };
/// let delete = move |_| vertigo::log::info!("deleting {:?}", checks.checked());
///
/// dom! {
///     <div>
///         <ul>{..items}</ul>
///         <button type="button" on_click={toggle_all}>"Select all"</button>
///         <button type="button" on_click={delete}>"Delete"</button>
///     </div>
/// };
/// ```
pub struct Checks<Id>(Rc<RefCell<Vec<Check<Id>>>>);

/// The id of an item and the state of its checkbox.
type Check<Id> = (Id, Value<bool>);

impl<Id> Clone for Checks<Id> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<Id> Default for Checks<Id> {
    fn default() -> Self {
        Self(Rc::default())
    }
}

impl<Id: Clone> Checks<Id> {
    /// The checkbox of item `id`, checked at first or not: `field` without a `checked`
    /// attribute, which from now on follows its state.
    pub fn field(&self, id: Id, field: DomElement, checked: bool) -> DomElement {
        let state = self.add(id, checked);
        field
            .attr(
                "checked",
                state.map(|checked| checked.then(|| "checked".to_string())),
            )
            .on_change_checked(move |checked| state.set(checked))
    }

    fn add(&self, id: Id, checked: bool) -> Value<bool> {
        let state = Value::new(checked);
        self.0.borrow_mut().push((id, state.clone()));
        state
    }

    /// Whether the list has no checkboxes.
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    /// The ids of the items checked now, in the order of the list.
    pub fn checked(&self) -> Vec<Id> {
        transaction(|context| {
            self.0
                .borrow()
                .iter()
                .filter(|(_, state)| state.get(context))
                .map(|(id, _)| id.clone())
                .collect()
        })
    }

    /// Checks all the items, or unchecks them when all are checked already.
    pub fn toggle_all(&self) {
        let checks = self.0.borrow();
        let all = transaction(|context| checks.iter().all(|(_, state)| state.get(context)));
        for (_, state) in checks.iter() {
            state.set(!all);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_in_the_order_of_the_list() {
        let checks = Checks::default();
        let first = checks.add('a', false);
        checks.add('b', true);
        checks.add('c', true);

        assert_eq!(checks.checked(), ['b', 'c']);

        first.set(true);
        assert_eq!(checks.checked(), ['a', 'b', 'c']);
    }

    #[test]
    fn toggle_all_checks_all_and_then_none() {
        let checks = Checks::default();
        checks.add(1, true);
        checks.add(2, false);

        checks.toggle_all();
        assert_eq!(checks.checked(), [1, 2], "some were unchecked");

        checks.toggle_all();
        assert_eq!(checks.checked(), [], "all were checked");
    }

    #[test]
    fn empty_list() {
        let checks = Checks::<u32>::default();
        assert!(checks.is_empty());
        assert_eq!(checks.checked(), []);

        checks.toggle_all();
        assert_eq!(checks.checked(), []);
    }
}
