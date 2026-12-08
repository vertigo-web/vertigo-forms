use vertigo::{Css, DomElement, DomElementRef, css, dom_element};

use crate::field_text;

/// Labels of [`DateTimeInputs`], and what a date without a time means.
#[derive(Clone)]
pub struct DateTimeParams {
    /// Label of the date field, read out by screen readers.
    pub date_label: String,
    /// Label of the time field.
    pub time_label: String,
    /// The time going with a date when the time field is empty: midnight, `00:00`, by default,
    /// f. ex. `23:59` for a deadline, which lasts until the end of its day.
    pub default_time: String,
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
            default_time: "00:00".to_string(),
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
/// `<input type="time">`, sent as one value written like that of
/// `<input type="datetime-local">`: `2026-12-24T18:30`.
///
/// In some browsers the picker of a `datetime-local` field has no button to close it and stays
/// open once a day is picked, while the calendar of a `date` field closes.
///
/// Only the app joins the two fields, reading them when the form is sent
/// ([`DateTimeRefs::read`]). Without JavaScript the form sends the value it was rendered with,
/// from a hidden field with the `name`.
///
/// ```
/// use vertigo::{dom, get_driver, to_json, AutoJsJson};
/// use vertigo_forms::{DateTimeInputs, DateTimeParams, Submit};
///
/// #[derive(AutoJsJson)]
/// struct EventForm {
///     starts_at: String,
/// }
///
/// let params = DateTimeParams::default();
/// let starts_at = DateTimeInputs::new("starts_at", "2026-12-24T18:30", &params);
/// let refs = starts_at.refs();
///
/// let submit = Submit::new();
/// let on_submit = submit.handler(
///     "/events",
///     move || Some(to_json(EventForm { starts_at: refs.read() })),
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
    saved: DomElement,
    date: DomElement,
    time: DomElement,
    default_time: String,
    css: Css,
}

/// The two fields of [`DateTimeInputs`], to read them when the form is sent.
#[derive(Clone)]
pub struct DateTimeRefs {
    date: DomElementRef,
    time: DomElementRef,
    default_time: String,
}

impl DateTimeRefs {
    /// The date and the time in the fields now, as `datetime-local` writes them; empty without
    /// a date, and with [`DateTimeParams::default_time`] for a date without a time.
    pub fn read(&self) -> String {
        join(
            &field_text(&self.date),
            &field_text(&self.time),
            &self.default_time,
        )
    }
}

impl DateTimeInputs {
    /// Fields of the form field `name`, showing `value`: written like that of
    /// `datetime-local`, maybe with seconds, which the time field leaves out, or only a date.
    pub fn new(name: &str, value: &str, params: &DateTimeParams) -> Self {
        let (date, time) = split(value);
        Self {
            saved: dom_element! {
                <input type="hidden" name={name.to_string()} value={value.to_string()} />
            },
            date: dom_element! {
                <input
                    type="date"
                    css={&params.field_css}
                    value={date.to_string()}
                    aria-label={&params.date_label}
                />
            },
            time: dom_element! {
                <input
                    type="time"
                    css={&params.field_css}
                    value={time.to_string()}
                    aria-label={&params.time_label}
                />
            },
            default_time: params.default_time.clone(),
            css: params.css.clone(),
        }
    }

    pub fn refs(&self) -> DateTimeRefs {
        DateTimeRefs {
            date: self.date.get_ref(),
            time: self.time.get_ref(),
            default_time: self.default_time.clone(),
        }
    }

    /// The fields in a `<span>`. `react` gives each of the two fields what it does on a change,
    /// f. ex. an `on_input`, or leaves it as it is: `|field| field`.
    pub fn render(self, react: impl Fn(DomElement) -> DomElement) -> DomElement {
        let Self {
            saved,
            date,
            time,
            css,
            ..
        } = self;
        let (date, time) = (react(date), react(time));
        dom_element! { <span {css}>{saved}{date}{time}</span> }
    }
}

/// The date and the time, `HH:MM`, of a value written like that of `datetime-local`.
fn split(value: &str) -> (&str, &str) {
    let (date, time) = value.split_once('T').unwrap_or((value, ""));
    (date, time.get(..5).unwrap_or(time))
}

/// A date and a time written like that of `datetime-local`.
fn join(date: &str, time: &str, default_time: &str) -> String {
    match (date.is_empty(), time.is_empty()) {
        (true, _) => String::new(),
        (false, true) => format!("{date}T{default_time}"),
        (false, false) => format!("{date}T{time}"),
    }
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

    #[test]
    fn join_writes_like_datetime_local() {
        assert_eq!(join("2026-12-24", "18:30", "00:00"), "2026-12-24T18:30");
    }

    #[test]
    fn join_gives_a_date_alone_the_default_time() {
        assert_eq!(join("2026-12-24", "", "00:00"), "2026-12-24T00:00");
        assert_eq!(join("2026-12-24", "", "23:59"), "2026-12-24T23:59");
    }

    #[test]
    fn join_without_a_date_is_empty() {
        assert_eq!(join("", "18:30", "00:00"), "");
        assert_eq!(join("", "", "00:00"), "");
    }
}
