use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    media::Items,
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
    let found: Vec<_> = sample::channels(COUNT)
        .iter()
        .filter(|channel| channel.title().to_lowercase().contains(&query))
        .cloned()
        .collect();
    let found = Items::new(found);
    let clear = (!query.is_empty()).then(|| {
        let state = app.channel_search.clone();
        IconButton::new("clear-channels", icon("close"), "Clear")
            .on_click(ui.act(move |_, window, cx| {
                state.update(cx, |state, cx| state.set_value("", window, cx))
            }))
            .into_any_element()
    });
    let field = search_field(
        &app.channel_search,
        glyph(icon("search"), 24., ColorRole::ON_SURFACE_VARIANT),
        clear,
    )
    .density(SearchFieldDensity::Dense);
    let bar = page_bar(
        ui,
        "Subscriptions",
        None,
        Some(
            row()
                .gap(rem(ITEM_GAP))
                .child(div().w(rem((ui.content() - 230.).min(280.))).child(field))
                .child(sort_button(app, ui, &SORT))
                .into_any_element(),
        ),
    );
    let content = column().child(if found.is_empty() {
        empty_state(
            ShapeKind::SoftBurst,
            "search_off",
            "No results",
            "Try different words.",
        )
    } else if !ui.wide {
        long_list(ui, "subscription", found.len(), |at, corners| {
            channel_row(ui, &found, at, corners)
        })
    } else {
        card_grid(ui, "subscription", 340., found.len(), |at, _| {
            channel_row(ui, &found, at, all(DENSE_CORNER))
        })
        .gap(rem(ITEM_GAP))
    });
    under_bar(
        bar,
        scroll_page(ui, "subscriptions", FULL_WIDTH, 0., content),
    )
}

fn channel_row(ui: &Ui, channels: &Items, index: usize, corners: Corners<Pixels>) -> Div {
    let item = Item::new("subscription", index, channels).of(Select::Subscriptions);
    let checked = ui.is_checked(&item);
    let row = Row::new(
        item.id(),
        item.media().title(),
        shaped(item.media(), ROW_COVER),
    )
    .details(format!("Uploaded {}", UPLOADED[index % UPLOADED.len()]))
    .corners(corners)
    .selected(checked);
    let row = if let Some(check) = ending(checked, false, None) {
        row.ending(check)
    } else if ui.selection.is_some() {
        row
    } else {
        row.trailing(tip(
            IconButton::new(("unsubscribe", index), icon("person_remove"), "Unsubscribe")
                .on_click(ui.act(|app, _, _| app.ask(Dialog::Unsubscribe))),
            ("unsubscribe", index),
            "Unsubscribe",
        ))
    };
    let ui = ui.clone();
    row.on_click(ui.press(&item))
        .child(MaterialContextMenu::new(
            (item.id(), "menu"),
            move |_, _| {
                let from = item.clone();
                MaterialMenu::new((item.id(), "items")).item(
                    MaterialMenuItem::new("Select")
                        .leading(menu_icon(icon("check_circle")))
                        .on_click(ui.act(move |app, _, _| app.selection = Selection::start(&from))),
                )
            },
        ))
}
