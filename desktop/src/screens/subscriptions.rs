use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Dialog, SomeApp},
    dimens::*,
    media::{Items, Media},
    screens::search::search_field,
    ui::*,
    views::{Listing, Order, Sort, in_order},
    words,
};

const LIST: Listing = Listing::new("subscriptions", &[Sort::Upload, Sort::Name]);

/// The channels in the picked order.
fn sorted(app: &SomeApp) -> Vec<Media> {
    let list = &app.subscriptions;
    let order = app.views.order(&LIST);
    if order.sort != Sort::Upload {
        return in_order(&list.channels, order);
    }
    // It isn't known of the others when they uploaded something. They stay last, by their names.
    let known = |channel: &&Media| list.upload(channel.id()).is_some();
    let (mut channels, others): (Vec<_>, Vec<_>) = list.channels.iter().partition(known);
    if order.reversed {
        channels.reverse();
    }
    let others: Vec<Media> = others.into_iter().cloned().collect();
    let others = in_order(&others, Order::by(Sort::Name));
    channels.into_iter().cloned().chain(others).collect()
}

pub fn page(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let query = app.channel_search.read(cx).value().trim().to_lowercase();
    let mut found = sorted(app);
    found.retain(|channel| channel.title().to_lowercase().contains(&query));
    let found = Items::new(found);
    let clear = (!query.is_empty()).then(|| {
        let state = app.channel_search.clone();
        let clear =
            IconButton::new("clear-channels", icon("close"), texts::clear()).on_click(ui.act(
                move |_, window, cx| state.update(cx, |state, cx| state.set_value("", window, cx)),
            ));
        tip(clear, "clear-channels", texts::clear())
    });
    let field = search_field(
        &app.channel_search,
        glyph(icon("search"), 24., ColorRole::ON_SURFACE_VARIANT),
        clear,
    )
    .density(SearchFieldDensity::Dense);
    let bar = page_bar(
        ui,
        texts::subscriptions(),
        None,
        Some(
            row()
                .gap(rem(ITEM_GAP))
                .child(div().w(rem((ui.content() - 230.).min(280.))).child(field))
                .child(sort_button(app, ui, &LIST))
                .into_any_element(),
        ),
    );
    let content = column().child(if app.subscriptions.is_empty() {
        empty_state(
            ShapeKind::SoftBurst,
            "subscriptions",
            texts::subscriptions_empty(),
            texts::subscriptions_empty_message(),
        )
    } else if found.is_empty() {
        empty_state(
            ShapeKind::SoftBurst,
            "search_off",
            texts::search_no_results(),
            texts::search_no_results_message(),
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
        row = row.details(texts::subscriptions_last_upload(words::ago(time)));
    }
    let row = if let Some(check) = ending(checked, false, None) {
        row.ending(check)
    } else if ui.selection.is_some() {
        row
    } else {
        let itself = Items::new(vec![item.media().clone()]);
        row.trailing(tip(
            IconButton::new(
                ("unsubscribe", index),
                icon("person_remove"),
                texts::subscriptions_unsubscribe(),
            )
            .on_click(ui.act(move |app, _, _| app.ask_about(Dialog::Unsubscribe, itself.clone()))),
            ("unsubscribe", index),
            texts::subscriptions_unsubscribe(),
        ))
    };
    let ui = ui.clone();
    row.on_click(ui.press(&item))
        .child(MaterialContextMenu::new(
            (item.id(), "menu"),
            move |_, _| {
                let from = item.clone();
                MaterialMenu::new((item.id(), "items")).item(
                    MaterialMenuItem::new(texts::select())
                        .leading(menu_icon(icon("check_circle")))
                        .on_click(ui.act(move |app, _, _| app.selection = Selection::start(&from))),
                )
            },
        ))
}
