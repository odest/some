use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, Page, SomeApp},
    dimens::*,
    sample,
    screens::search::search_field,
    ui::*,
};

const UPLOADED: [&str; 4] = ["24 min. ago", "1 hr. ago", "2 days ago", "4 mo. ago"];
const COUNT: usize = 24;
const SORT: Sort = Sort {
    key: "channel-sort",
    turned: "channel-turned",
    options: &["Latest upload", "Name"],
};

pub fn page(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let query = app.channel_search.read(cx).value().to_lowercase();
    let found: Vec<usize> = (0..COUNT)
        .filter(|index| sample::channel(*index).to_lowercase().contains(&query))
        .collect();
    let end = if query.is_empty() {
        sort_button(app, ui, &SORT).into_any_element()
    } else {
        let state = app.channel_search.clone();
        IconButton::new("clear-channels", icon("close"), "Clear")
            .on_click(ui.act(move |_, window, cx| {
                state.update(cx, |state, cx| state.set_value("", window, cx))
            }))
            .into_any_element()
    };
    let content = column()
        .gap(rem(16.))
        .child(
            div()
                .w_full()
                // The selection's toolbar takes the field's place.
                .when(ui.selection.is_some(), |field| field.invisible())
                .child(search_field(
                    &app.channel_search,
                    back_button(ui),
                    Some(end),
                )),
        )
        .child(if found.is_empty() {
            empty_state(
                ShapeKind::SoftBurst,
                "search_off",
                "No results",
                "Try different words.",
            )
        } else {
            segments(found.len(), |at, corners| {
                channel_row(ui, found[at], corners)
            })
        });
    scroll_page(ui, "subscriptions", LIST_MAX_WIDTH, 16., content)
}

fn channel_row(ui: &Ui, index: usize, corners: Corners<Pixels>) -> Div {
    let item = Item::new("subscription", index, Kind::Video).of(Select::Subscriptions, COUNT);
    let checked = ui.is_checked(item);
    let row = Row::new(item.id(), sample::channel(index), avatar(index, ROW_COVER))
        .details(format!("Uploaded {}", UPLOADED[index % UPLOADED.len()]))
        .corners(corners)
        .selected(checked);
    let row = if let Some(check) = ending(checked, false, None) {
        row.ending(check)
    } else if ui.selection.is_some() {
        row
    } else if ui.width >= MEDIUM {
        row.trailing(
            material_button(("unsubscribe", index), ButtonVariant::Tonal)
                .icon(icon("person_remove"))
                .child("Unsubscribe")
                .on_click(ui.act(|app, _, _| app.ask(Dialog::Unsubscribe))),
        )
    } else {
        row.trailing(
            IconButton::new(("unsubscribe", index), icon("person_remove"), "Unsubscribe")
                .variant(IconButtonVariant::Tonal)
                .on_click(ui.act(|app, _, _| app.ask(Dialog::Unsubscribe))),
        )
    };
    let ui = ui.clone();
    row.on_click(ui.press(item, move |app, _| app.open(Page::Channel(index))))
        .child(MaterialContextMenu::new(
            (item.id(), "menu"),
            move |_, _| {
                MaterialMenu::new((item.id(), "items")).item(
                    MaterialMenuItem::new("Select")
                        .leading(menu_icon(icon("check_circle")))
                        .on_click(ui.act(move |app, _, _| app.selection = Selection::start(item))),
                )
            },
        ))
}
