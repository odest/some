use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    media::{Items, Media},
    screens::search::search_field,
    system,
    ui::*,
    words,
};

const SORT: Sort = Sort {
    key: "channel-sort",
    turned: "channel-turned",
    options: &["Latest upload", "Name"],
};

/// The channels in the picked order.
fn sorted(app: &SomeApp) -> Vec<Media> {
    let list = &app.subscriptions;
    let turned = app.is_on(SORT.turned);
    let mut channels = list.channels.to_vec();
    if app.picked(SORT.key) == Some(1) {
        channels.sort_by(|a, b| system::compare(&a.title(), &b.title()));
        if turned {
            channels.reverse();
        }
    } else if turned {
        // The others stay last: it isn't known when they uploaded something.
        let known = channels.partition_point(|channel| list.upload(channel.id()).is_some());
        channels[..known].reverse();
    }
    channels
}

pub fn page(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let query = app.channel_search.read(cx).value().trim().to_lowercase();
    let mut found = sorted(app);
    found.retain(|channel| channel.title().to_lowercase().contains(&query));
    let found = Items::new(found);
    let clear = (!query.is_empty()).then(|| {
        let state = app.channel_search.clone();
        IconButton::new("clear-channels", icon("close"), "Clear").on_click(ui.act(
            move |_, window, cx| state.update(cx, |state, cx| state.set_value("", window, cx)),
        ))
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
    let content = column().child(if app.subscriptions.is_empty() {
        empty_state(
            ShapeKind::SoftBurst,
            "subscriptions",
            "No subscriptions",
            "Channels you subscribe to show up here.",
        )
    } else if found.is_empty() {
        empty_state(
            ShapeKind::SoftBurst,
            "search_off",
            "No results",
            "Try different words.",
        )
    } else if !ui.wide {
        long_list(ui, "subscription", found.len(), |at, corners| {
            channel_row(app, ui, &found, at, corners)
        })
    } else {
        row_grid(ui, "subscription", 340., found.len(), |at| {
            channel_row(app, ui, &found, at, all(DENSE_CORNER))
        })
    });
    under_bar(
        bar,
        scroll_page(ui, "subscriptions", FULL_WIDTH, 0., content),
    )
}

fn channel_row(
    app: &SomeApp,
    ui: &Ui,
    channels: &Items,
    index: usize,
    corners: Corners<Pixels>,
) -> Div {
    let item = Item::new("subscription", index, channels).of(Select::Subscriptions);
    let checked = ui.is_checked(&item);
    let mut row = Row::new(
        item.id(),
        item.media().title(),
        shaped(item.media(), ROW_COVER),
    )
    .corners(corners)
    .selected(checked);
    if let Some(time) = app.subscriptions.upload(item.media().id()) {
        row = row.details(format!("Uploaded {}", words::ago(time)));
    }
    let row = if let Some(check) = ending(checked, false, None) {
        row.ending(check)
    } else if ui.selection.is_some() {
        row
    } else {
        let itself = Items::new(vec![item.media().clone()]);
        row.trailing(tip(
            IconButton::new(("unsubscribe", index), icon("person_remove"), "Unsubscribe").on_click(
                ui.act(move |app, _, _| app.ask_about(Dialog::Unsubscribe, itself.clone())),
            ),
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
