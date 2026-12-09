<!-- markdownlint-configure-file { "no-duplicate-heading": { "siblings_only": true } } -->

<!-- markdownlint-disable-next-line first-line-h1 -->
## Unreleased

### Added

* `Pagination` - links to the pages of a long list: to the previous page and the next
  (`rel="prev"`, `rel="next"`), and between them the numbers of the pages around the current one,
  the first and the last, with a gap for the rest, or where the reader is, f. ex. "Page 2 of 57"
  (`PageNumbers`). Always as many items, so that the links don't move from page to page. A page
  past the last one, of a list grown shorter, leads back to it. Plain links, working without
  JavaScript. `PaginationParams` set the texts and the look, `PaginationParams::for_stylesheet`
  is for links styled by a stylesheet of the app
* `Suggest` - a text field of the app with suggestions from a source of the app, f. ex.
  a server, asked a while after the last key, the answer to an older question dropped, and
  a question still waiting when the field leaves the page not asked. A combobox: the arrows,
  Enter (or other keys of `SuggestParams::enter_keys`), Escape and the mouse, with
  `aria-activedescendant`, the highlighted suggestion kept in view and on the same one when the
  answer comes. The keys of an input method, f. ex. Enter confirming a word written in Japanese,
  are left to it. Without JavaScript it's the plain field, with the browser's own suggestions.
  `SuggestParams` set the delay, the length typed before asking, the keys and the look, and the
  text of the field can be kept in a `Value` of the app (`Suggest::with_query`), also what was
  typed before the app started. `SuggestParams::for_stylesheet` is for a list styled by
  a stylesheet of the app.
* `ChunkedUpload` - a plain form with a file, which the browser posts whole without JavaScript,
  sent by the app in parts of `ChunkedUploadParams::chunk_size`, f. ex. for a proxy taking only
  so much in one request. The content of the file stays in the browser. A part cut off, or with
  nothing moving in it for `idle_timeout`, goes again up to `retries` times, and one finding the
  server busy (`409`) for `busy_wait`. The last part, once it has wholly gone, isn't sent again
  without an answer, so that the server doesn't take the file twice. A second submit while the
  form goes is ignored, and the upload ends when the form leaves the page.
  `ChunkedUpload::view` shows a bar and a message of how it goes (`UploadStatus`), which a screen
  reader reads out. Where a part belongs goes in the headers `Chunk-Id`, `Chunk-Offset` and
  `Chunk-Total` (`CHUNK_ID`, ...), which `serwus::utils::chunked_upload` reads
* `Submit` - a plain `<form method="post">`, which works without JavaScript, sent by the app
  without loading the page anew: the same fields as JSON, with `Accept: application/json`, and
  the address the server would redirect a browser to in the answer (`FormRedirect`). Its button
  is disabled while the form is being sent, a second submit then is ignored, and a failure keeps
  what was typed and tells why, f. ex. with the server's text (`Submit::error`). Also alone:
  `submit_form`, and `field_text` and `field_checked`, which read a field as it is now, also what
  was typed before the app started
* `Checks` - checkboxes of the items of a list, plain ones in a form, with the ids of the checked
  ones and "select all"
* `DateTimeInputs` - a date and a time as two fields, `{name}_date` and `{name}_time`, which
  a browser posts and the app sends alike, for the server to join, with `DateTimeParams` and
  `DateTimeRefs`
* `ScrollToTop` - a button in the corner of the window back to the top of the page, shown once
  it's scrolled down, also after a reload halfway down, with `ScrollToTopParams`. The page goes up
  smoothly, or at once with `prefers-reduced-motion`

### Changed

* Updated to vertigo 0.15.2
* `Modal` takes its `title` as `Computed<String>`, so it may change while the window is open, f. ex.
  with what the window shows. `title="..."` and `title={a_string}` read as before

### Fixed

* `PhotoPopup` opened from a `Modal`, f. ex. by a `PhotoGallery` in it, closed the window under it
  too on Escape, instead of only itself. Now it's on top of the window, as a `Modal` opened from
  another, and the keys go to the one on top
* The page under a `PhotoPopup` scrolled, f. ex. with the arrows up and down or Space, which it
  doesn't under a `Modal`
* The keyboard left a `PhotoPopup` for the page under it, with Tab past its last button or
  Shift+Tab from the popup or its first button. Now it stays in the popup, as in a `Modal`: Tab
  past the last button comes back round to the popup, and Shift+Tab goes from the first button to
  the last

## 0.2.5 - 2026-11-29

### Breaking

* `DragGroupsParams` takes the type of the items too, `DragGroupsParams<G, I>` - inferred where
  it's built
* `TooltipParams` has the field `control` - a struct literal without it needs
  `..TooltipParams::default()`

### Added

* `prepare_image` - a picture scaled down and made a JPEG by the browser, or kept as it is, with
  `PrepareImage`, `PreparedImage` and `ImageKind`
* `Modal` - a dialog over the whole page, closed by Escape, its close button or a click beside it,
  with `ModalParams` and `RenderModalContent`
* `DragGroupsParams::render_item_aside` - what stands at the end of an item, beside its button,
  with `RenderItemAside`, and `DragGroupsParams::item_box_css`
* `TooltipParams::control` - a `Tooltip` on a button or another control, which keeps its press,
  tap, Enter and Space

### Changed

* Updated to vertigo 0.15

### Fixed

* `PhotoPopup` left the focus nowhere once closed, instead of on what opened it
* `DragGroups` put the picked item down on Escape anywhere in it, f. ex. in a `Modal` opened
  from it
* `DragGroups` lost the focus when the groups changed, f. ex. after Enter on "here"
* `PhotoPopup` and `Tooltip` brought the formatting of floats into the app's wasm, about 20 KB

## 0.2.4 - 2026-11-16

### Breaking

* `MultiSelect` needs `params` - `params={}` keeps how it worked and looked

### Added

* `Tooltip` - text next to an element, shown on hover, tap or focus, with `TooltipParams`
* `DragGroups` - items moved between groups by dragging, or picked and put with a tap, click or
  keyboard, with `DragGroup`, `DragMove` and `DragGroupsParams`
* `PhotoPopup` - a photo over the whole page, with buttons, arrow keys and swipe going through
  the photos, with `Photo` and `PhotoPopupParams`
* `PhotoGallery` - thumbnails, each a link to its photo, opening it in a `PhotoPopup`
* `MultiSelectParams`: `MultiSelectMode::Exclusive` (a click selects only the clicked option, as in
  `<select multiple>`), a `none_label` button clearing the selection, and CSS of the buttons
* `MultiSelect`: buttons tell whether they are selected in `aria-pressed`
* `StringValue`, `ListValue`, `DictValue`, `MultiValue` and `BoolValue` exported from `form`,
  so a field can be built on a shared `Value`

### Changed

* Updated to vertigo 0.14.4

## 0.2.3 - 2026-10-21

### Changed

* Updated to vertigo 0.14

## 0.2.2 - 2026-10-14

### Added

* `with_stable_loader` and `WithStableLoader` - a loader that renders once, when the resource first becomes ready,
  and keeps the rendered content on later `Loading`/`Error`, so edit forms survive background re-fetches

### Fixed

* Set `type="button"` for buttons inside forms which are not submits
* `ResourceTable`: the error of a failed delete is shown below the row
* `ResourceTable`: a row keeps its state (edit form with what was typed in, error message) when it is rendered anew
  because its item changed or came back, f. ex. after an optimistic update or removal is rolled back
* `ResourceTable`: "Cancel" drops the changes made in the form, the next edit starts from the item

## 0.2.1 - 2026-09-07

### Changed

* Updated to vertigo 0.13

## 0.2.0 - 2026-07-01

### Added

* `ResourceTable`
* `ImageUpload` helper struct to `DropImageFile`
* "Select file" button to `DropImageFile`
* Optional render customization slots to `LoginParams` (`header`, `footer`, `render_username`, `render_password`, `render_submit`)

### Fixed

* Positioning of `SelectSearch`, `Popup` and `MultiDropDown` popups
* `SelectSearch` sorting

### Changed

* Updated to vertigo 0.12

## 0.1.3 - 2026-03-05

### Added

* Added dynamic attributes to various components

  (DropImageFile, Popup, PopupOnHover, SearchPanel, TabsHeader, TabsContent, TabsContentMapped)

### Changed

* Updated to vertigo 0.11

## 0.1.2 - 2026-01-05

### Changed

* Updated to vertigo 0.10

## 0.1.1 - 2025-12-04

### Changed

* Updated to vertigo 0.9

### Fixed

* `DictSelect` now generates empty option only if initial value does not match any of provided options

## 0.1.0 - 2025-09-17

### Added

* `Input`, `InputWithButton`,
* `Switch`,
* `Select`, `DictSelect`, `SelectSearch`, `MultiSelect`, `MultiDropDown`
* `SearchPanel`,
* `DropImageFile`,
* `Tabs`,
* `Login`
* `Spinner`
* `WithLoader`
* `Form`
