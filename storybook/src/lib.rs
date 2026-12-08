use std::{fmt, rc::Rc};
use vertigo::{DomNode, css, dom, main, router::Router};
use vertigo_forms::{Tab, Tabs, TabsParams};

mod chunked_upload;
mod drag_groups;
mod drop_image_file;
mod form;
mod input;
mod login;
mod modal;
mod multi_drop_down;
mod multi_select;
mod pagination;
mod photo_popup;
mod popup;
mod resource_table;
mod scroll_to_top;
mod search_panel;
mod select;
mod select_search;
mod submit;
mod suggest;
mod switch;
mod tabs;
mod tooltip;
mod with_loader;
mod with_stable_loader;

#[main]
fn render() -> DomNode {
    #[derive(Clone, PartialEq, Eq, Hash)]
    enum TabRoute {
        Input,
        Popup,
        Tooltip,
        PhotoPopup,
        Modal,
        ScrollToTop,
        Pagination,
        MultiSelect,
        MultiDropDown,
        DragGroups,
        Switch,
        Select,
        SelectSearch,
        Suggest,
        SearchPanel,
        Submit,
        ChunkedUpload,
        Form,
        ResourceTable,
        Tabs,
        DropFile,
        Login,
        Spinner,
        WithLoader,
        WithStableLoader,
    }

    impl From<String> for TabRoute {
        fn from(path: String) -> Self {
            // A plain form posted by the browser comes back with what it sent in the query
            match path.split(['?', '#']).next().unwrap_or_default() {
                "/input" => Self::Input,
                "/popup" => Self::Popup,
                "/tooltip" => Self::Tooltip,
                "/photo_popup" => Self::PhotoPopup,
                "/modal" => Self::Modal,
                "/scroll_to_top" => Self::ScrollToTop,
                "/pagination" => Self::Pagination,
                "/multi_select" => Self::MultiSelect,
                "/multi_drop_down" => Self::MultiDropDown,
                "/drag_groups" => Self::DragGroups,
                "/switch" => Self::Switch,
                "/select" => Self::Select,
                "/select_search" => Self::SelectSearch,
                "/suggest" => Self::Suggest,
                "/search_panel" => Self::SearchPanel,
                "/submit" => Self::Submit,
                "/chunked_upload" => Self::ChunkedUpload,
                "/form" => Self::Form,
                "/resource_table" => Self::ResourceTable,
                "/tabs" => Self::Tabs,
                "/drop_file" => Self::DropFile,
                "/login" => Self::Login,
                "/spinner" => Self::Spinner,
                "/with_loader" => Self::WithLoader,
                "/with_stable_loader" => Self::WithStableLoader,
                _ => Self::Input,
            }
        }
    }

    impl fmt::Display for TabRoute {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Input => write!(f, "/input"),
                Self::Popup => write!(f, "/popup"),
                Self::Tooltip => write!(f, "/tooltip"),
                Self::PhotoPopup => write!(f, "/photo_popup"),
                Self::Modal => write!(f, "/modal"),
                Self::ScrollToTop => write!(f, "/scroll_to_top"),
                Self::Pagination => write!(f, "/pagination"),
                Self::MultiSelect => write!(f, "/multi_select"),
                Self::MultiDropDown => write!(f, "/multi_drop_down"),
                Self::DragGroups => write!(f, "/drag_groups"),
                Self::Switch => write!(f, "/switch"),
                Self::Select => write!(f, "/select"),
                Self::SelectSearch => write!(f, "/select_search"),
                Self::Suggest => write!(f, "/suggest"),
                Self::SearchPanel => write!(f, "/search_panel"),
                Self::Submit => write!(f, "/submit"),
                Self::ChunkedUpload => write!(f, "/chunked_upload"),
                Self::Form => write!(f, "/form"),
                Self::ResourceTable => write!(f, "/resource_table"),
                Self::Tabs => write!(f, "/tabs"),
                Self::DropFile => write!(f, "/drop_file"),
                Self::Login => write!(f, "/login"),
                Self::Spinner => write!(f, "/spinner"),
                Self::WithLoader => write!(f, "/with_loader"),
                Self::WithStableLoader => write!(f, "/with_stable_loader"),
            }
        }
    }

    let tabs = vec![
        Tab {
            key: TabRoute::Input,
            name: "Input".to_string(),
            render: Rc::new(|_| input::input()),
        },
        Tab {
            key: TabRoute::Popup,
            name: "Popup".to_string(),
            render: Rc::new(|_| popup::popup()),
        },
        Tab {
            key: TabRoute::Tooltip,
            name: "Tooltip".to_string(),
            render: Rc::new(|_| tooltip::tooltip()),
        },
        Tab {
            key: TabRoute::PhotoPopup,
            name: "Photo Popup".to_string(),
            render: Rc::new(|_| photo_popup::photo_popup()),
        },
        Tab {
            key: TabRoute::Modal,
            name: "Modal".to_string(),
            render: Rc::new(|_| modal::modal()),
        },
        Tab {
            key: TabRoute::ScrollToTop,
            name: "Scroll To Top".to_string(),
            render: Rc::new(|_| scroll_to_top::scroll_to_top()),
        },
        Tab {
            key: TabRoute::Pagination,
            name: "Pagination".to_string(),
            render: Rc::new(|_| pagination::pagination()),
        },
        Tab {
            key: TabRoute::Switch,
            name: "Switch".to_string(),
            render: Rc::new(|_| switch::switch()),
        },
        Tab {
            key: TabRoute::Select,
            name: "Select".to_string(),
            render: Rc::new(|_| select::select()),
        },
        Tab {
            key: TabRoute::MultiSelect,
            name: "MultiSelect".to_string(),
            render: Rc::new(|_| multi_select::multi_select()),
        },
        Tab {
            key: TabRoute::MultiDropDown,
            name: "MultiDropDown".to_string(),
            render: Rc::new(|_| multi_drop_down::multi_drop_down()),
        },
        Tab {
            key: TabRoute::DragGroups,
            name: "Drag Groups".to_string(),
            render: Rc::new(|_| drag_groups::drag_groups()),
        },
        Tab {
            key: TabRoute::SelectSearch,
            name: "Select/Search".to_string(),
            render: Rc::new(|_| select_search::select_search()),
        },
        Tab {
            key: TabRoute::Suggest,
            name: "Suggest".to_string(),
            render: Rc::new(|_| suggest::suggest()),
        },
        Tab {
            key: TabRoute::SearchPanel,
            name: "Search Panel".to_string(),
            render: Rc::new(|_| search_panel::search_panel()),
        },
        Tab {
            key: TabRoute::Submit,
            name: "Submit".to_string(),
            render: Rc::new(|_| submit::submit()),
        },
        Tab {
            key: TabRoute::ChunkedUpload,
            name: "Chunked Upload".to_string(),
            render: Rc::new(|_| chunked_upload::chunked_upload()),
        },
        Tab {
            key: TabRoute::Form,
            name: "Form".to_string(),
            render: Rc::new(|_| form::form()),
        },
        Tab {
            key: TabRoute::ResourceTable,
            name: "Resource Table".to_string(),
            render: Rc::new(|_| resource_table::resource_table()),
        },
        Tab {
            key: TabRoute::Tabs,
            name: "Tabs".to_string(),
            render: Rc::new(|_| tabs::tabs()),
        },
        Tab {
            key: TabRoute::DropFile,
            name: "Drop Image File".to_string(),
            render: Rc::new(|_| drop_image_file::drop_file()),
        },
        Tab {
            key: TabRoute::Login,
            name: "Login".to_string(),
            render: Rc::new(|_| login::login()),
        },
        Tab {
            key: TabRoute::Spinner,
            name: "Spinner".to_string(),
            render: Rc::new(|_| dom! { <vertigo_forms::Spinner /> }),
        },
        Tab {
            key: TabRoute::WithLoader,
            name: "With Loader".to_string(),
            render: Rc::new(|_| with_loader::with_loader()),
        },
        Tab {
            key: TabRoute::WithStableLoader,
            name: "With Stable Loader".to_string(),
            render: Rc::new(|_| with_stable_loader::with_stable_loader()),
        },
    ];

    let current_tab = Router::<TabRoute>::new_history_router();

    dom! {
        <html>
            <head>
                <title>"Vertigo Forms Storybook"</title>
            </head>
            <body>
                    <Tabs
                        {&current_tab}
                        {tabs}
                        params={bordered_tabs()}
                    />
            </body>
        </html>
    }
}

pub fn bordered_tabs() -> TabsParams {
    TabsParams {
        header_item_add_css: css! {"
            border: 1px solid black;
            padding: 0px 10px;
        "},
        header_active_item_add_css: css! {"
            background-color: lightgray;
        "},
        content_css: css! {"
            border: solid 1px black;
            padding: 5px 10px;
        "},
        container_css: css! {"
            margin: 10px;
        "},
        ..Default::default()
    }
}
