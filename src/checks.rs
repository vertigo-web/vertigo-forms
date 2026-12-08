use std::{cell::RefCell, rc::Rc};

use vertigo::{DomElement, DomElementRef};

use crate::field_checked;

/// Checkboxes of the items of a list, to do something with the checked ones, f. ex. delete
/// them, and to check them all at once.
///
/// Each checkbox ([`Checks::field`]) stays a plain `<input type="checkbox">` with its `name`
/// and `value`, so a form with them works without JavaScript. Its state is its own, as in
/// a page without an app: [`Checks::checked`] reads which are checked in the page now, as
/// a form sends them, also those clicked before the app started, and [`Checks::toggle_all`]
/// checks or unchecks them there.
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

/// The id of an item and its checkbox.
type Check<Id> = (Id, DomElementRef);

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
    /// attribute.
    pub fn field(&self, id: Id, field: DomElement, checked: bool) -> DomElement {
        let field = match checked {
            true => field.attr("checked", "checked"),
            false => field,
        };
        self.0.borrow_mut().push((id, field.get_ref()));
        field
    }

    /// Whether the list has no checkboxes.
    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    /// The ids of the items checked now, in the order of the list.
    pub fn checked(&self) -> Vec<Id> {
        self.0
            .borrow()
            .iter()
            .filter(|(_, field)| field_checked(field))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Checks all the items, or unchecks them when all are checked already.
    pub fn toggle_all(&self) {
        let checks = self.0.borrow();
        let all = checks.iter().all(|(_, field)| field_checked(field));
        for (_, field) in checks.iter() {
            // What the checkbox shows and a form sends, as its attribute is only what it
            // started with. Set so, it fires no event, so no code of the app runs while the list
            // is borrowed.
            field.dom_access().set("checked", (!all).into()).exec();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Which of the checkboxes are checked is in the page: the e2e tests of the story "Submit"
    // check that.

    #[test]
    fn empty_list() {
        let checks = Checks::<u32>::default();
        assert!(checks.is_empty());
        assert!(checks.checked().is_empty());

        checks.toggle_all();
        assert!(checks.checked().is_empty());
    }
}
