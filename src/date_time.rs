use vertigo::{Css, DomElement, DomElementRef, css, dom_element};

use crate::field_text;

/// Labels of [`DateTimeInputs`], and how they look.
#[derive(Clone)]
pub struct DateTimeParams {
    /// Label of the date field, read out by screen readers.
    pub date_label: String,
    /// Label of the time field.
    pub time_label: String,
    /// How the two fields stand: side by side by default.
    pub css: Css,
    /// How each of the fields looks: sharing the width by default.
    pub field_css: Css,
}

impl Default for DateTimeParams {
    fn default() -> Self {
        Self {
            date_label: "Date".to_string(),
            time_label: "Time".to_string(),
            css: css! {"
                display: flex;
                gap: 8px;
            "},
            field_css: css! {"
                flex: 1 1 0;
                min-width: 0;
            "},
        }
    }
}

/// A date and a time as two fields side by side, `<input type="date">` and
/// `<input type="time">`, which are the form fields `{name}_date` (`2026-12-24`) and
/// `{name}_time` (`18:30`). The server joins them, f. ex. into `2026-12-24T18:30` as
/// `<input type="datetime-local">` writes it, and decides what a date without a time means.
///
/// In some browsers the picker of a `datetime-local` field has no button to close it and stays
/// open once a day is picked, while the calendar of a `date` field closes.
///
/// The form gets the same two fields however it's sent: without JavaScript, or before the app
/// starts, the browser posts them as they are, and the app sends what [`DateTimeRefs`] reads
/// from them, f. ex. with [`Submit`](crate::Submit).
///
/// ```
/// use vertigo::{dom, get_driver, to_json, AutoJsJson};
/// use vertigo_forms::{DateTimeInputs, DateTimeParams, Submit};
///
/// // The fields a browser posts
/// #[derive(AutoJsJson)]
/// struct EventForm {
///     starts_at_date: String,
///     starts_at_time: String,
/// }
///
/// let params = DateTimeParams::default();
/// let starts_at = DateTimeInputs::new("starts_at", "2026-12-24T18:30", &params);
/// let refs = starts_at.refs();
///
/// let submit = Submit::new();
/// let on_submit = submit.handler(
///     "/events",
///     move || {
///         Some(to_json(EventForm {
///             starts_at_date: refs.date(),
///             starts_at_time: refs.time(),
///         }))
///     },
///     |location| async move { get_driver().history_push(&location) },
/// );
///
/// dom! {
///     <form method="post" action="/events" {on_submit}>
///         {starts_at.render(|field| field)}
///         <button type="submit">"Save"</button>
///     </form>
/// };
/// ```
pub struct DateTimeInputs {
    date: DomElement,
    time: DomElement,
    css: Css,
}

/// The two fields of [`DateTimeInputs`], to read them when the form is sent.
#[derive(Clone)]
pub struct DateTimeRefs {
    date: DomElementRef,
    time: DomElementRef,
}

impl DateTimeRefs {
    /// The date in the field now, `2026-12-24`, empty without one: the field `{name}_date`.
    pub fn date(&self) -> String {
        field_text(&self.date)
    }

    /// The time in the field now, `18:30`, empty without one: the field `{name}_time`.
    pub fn time(&self) -> String {
        field_text(&self.time)
    }
}

impl DateTimeInputs {
    /// The fields `{name}_date` and `{name}_time` of a form, showing `value`: written like that
    /// of `datetime-local`, maybe with seconds, which the time field leaves out, or only a date.
    pub fn new(name: &str, value: &str, params: &DateTimeParams) -> Self {
        let (date, time) = split(value);
        Self {
            date: dom_element! {
                <input
                    type="date"
                    name={format!("{name}_date")}
                    css={&params.field_css}
                    value={date.to_string()}
                    aria-label={&params.date_label}
                />
            },
            time: dom_element! {
                <input
                    type="time"
                    name={format!("{name}_time")}
                    css={&params.field_css}
                    value={time.to_string()}
                    aria-label={&params.time_label}
                />
            },
            css: params.css.clone(),
        }
    }

    /// The fields, to read them when the form is sent.
    pub fn refs(&self) -> DateTimeRefs {
        DateTimeRefs {
            date: self.date.get_ref(),
            time: self.time.get_ref(),
        }
    }

    /// The fields in a `<span>`. `react` gives each of the two fields what it does on a change,
    /// f. ex. an `on_input`, or leaves it as it is: `|field| field`.
    pub fn render(self, react: impl Fn(DomElement) -> DomElement) -> DomElement {
        let Self { date, time, css } = self;
        let (date, time) = (react(date), react(time));
        dom_element! { <span {css}>{date}{time}</span> }
    }
}

/// The date and the time, `HH:MM`, of a value written like that of `datetime-local`.
fn split(value: &str) -> (&str, &str) {
    let (date, time) = value.split_once('T').unwrap_or((value, ""));
    (date, time.get(..5).unwrap_or(time))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_shows_minutes_without_seconds() {
        assert_eq!(split("2026-12-24T18:30"), ("2026-12-24", "18:30"));
        assert_eq!(split("2026-12-24T18:30:15"), ("2026-12-24", "18:30"));
    }

    #[test]
    fn split_of_a_date_alone_or_nothing() {
        assert_eq!(split("2026-12-24"), ("2026-12-24", ""));
        assert_eq!(split(""), ("", ""));
    }
}
