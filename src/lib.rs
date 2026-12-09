use std::{collections::HashMap, fmt::Display, str::FromStr};

pub mod button;
mod checks;
mod chunked_upload;
mod date_time;
mod drag_groups;
mod drop_image_file;
pub mod form;
mod image_upload;
mod input;
pub mod login;
mod modal;
mod pagination;
mod photo_popup;
mod popup;
mod prepare_image;
pub mod resource_table;
mod scroll_to_top;
mod search_panel;
mod select;
mod select_search;
mod spinner;
mod submit;
mod suggest;
mod switch;
mod tabs;
mod tooltip;
mod window_stack;
mod with_loader;

pub use {
    button::{Button, ButtonColor, ButtonVariant, TableButton},
    checks::Checks,
    chunked_upload::{
        CHUNK_ID, CHUNK_OFFSET, CHUNK_TOTAL, ChunkedUpload, ChunkedUploadParams, UploadStatus,
    },
    date_time::{DateTimeInputs, DateTimeParams, DateTimeRefs},
    drag_groups::{
        DragGroup, DragGroupAttrs, DragGroups, DragGroupsParams, DragMove, OnDragMove,
        RenderDragItem, RenderGroupFooter, RenderGroupHeader, RenderItemAside,
    },
    drop_image_file::{DropImageFile, DropImageFileParams, image_as_uri, name_to_mime},
    image_upload::ImageUpload,
    input::{Input, InputWithButton, InputWithButtonParams, ListInput},
    modal::{Modal, ModalParams, RenderModalContent},
    pagination::{PageHref, PageNumbers, Pagination, PaginationParams},
    photo_popup::{Photo, PhotoGallery, PhotoGalleryParams, PhotoPopup, PhotoPopupParams},
    popup::{Popup, PopupOnHover, PopupParams},
    prepare_image::{ImageKind, PrepareImage, PreparedImage, prepare_image},
    scroll_to_top::{ScrollToTop, ScrollToTopParams},
    search_panel::{SearchPanel, SearchPanelParams, SearchResult},
    select::{
        DictSelect, MultiDropDown, MultiDropDownParams, MultiSelect, MultiSelectMode,
        MultiSelectParams, Select,
    },
    select_search::{SelectSearch, SelectSearchParams},
    spinner::Spinner,
    submit::{FormRedirect, Submit, field_checked, field_text, submit_form},
    suggest::{Suggest, SuggestParams},
    switch::{Switch, SwitchParams},
    tabs::{Tab, Tabs, TabsContent, TabsContentMapped, TabsHeader, TabsParams},
    tooltip::{Tooltip, TooltipParams},
    with_loader::{WithLoader, WithStableLoader, with_loader, with_stable_loader},
};

pub type ValidationErrors = HashMap<String, String>;

pub fn parse<T>(value: String, field: &'static str, errors: &mut ValidationErrors) -> Option<T>
where
    T: FromStr,
    <T as FromStr>::Err: Display,
{
    match value.parse() {
        Ok(price) => Some(price),
        Err(err) => {
            errors.insert(field.to_string(), err.to_string());
            None
        }
    }
}

pub fn nonify(value: String) -> Option<String> {
    Some(value).filter(|v| !v.trim().is_empty())
}

pub fn parse_optional<T>(
    value: String,
    field: &'static str,
    errors: &mut ValidationErrors,
) -> Option<T>
where
    T: FromStr,
    <T as FromStr>::Err: Display,
{
    match nonify(value) {
        Some(value) => parse(value, field, errors),
        None => None,
    }
}
