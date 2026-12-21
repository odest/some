use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::{
    app::{Page, SomeApp},
    dimens::*,
    sample,
    screens::search::search_field,
    ui::*,
};

const UPLOADED: [&str; 4] = ["3 hours ago", "2 days ago", "1 week ago", "4 months ago"];

pub fn page(app: &SomeApp, ui: &Ui, cx: &App) -> Div {
    let query = app.channel_search.read(cx).value().to_lowercase();
    let found: Vec<usize> = (0..24)
        .filter(|index| sample::channel(*index).to_lowercase().contains(&query))
        .collect();
    let back = back_button(ui).into_any_element();
    let content = column()
        .gap(rem(16.))
        .child(search_field(
            ui,
            &app.channel_search,
            Some(back),
            !query.is_empty(),
        ))
        .child(if found.is_empty() {
            empty_state("search", "No results", "Try different words.")
        } else {
            segments(found.len(), 1, |at, corners| {
                let index = found[at];
                Row::new(
                    ("subscription", index),
                    sample::channel(index),
                    avatar(index, ROW_COVER),
                )
                .details(format!("Uploaded {}", UPLOADED[index % UPLOADED.len()]))
                .corners(corners)
                .trailing(
                    div().pr(rem(4.)).child(
                        material_button(("unsubscribe", index), ButtonVariant::Tonal)
                            .icon(icon("person_remove"))
                            .child("Unsubscribe")
                            .on_click(ui.act(|app, _, cx| app.say("Unsubscribed", cx))),
                    ),
                )
                .on_click(ui.open(Page::Channel(index)))
            })
        });
    scroll_page(ui, "subscriptions", LIST_MAX_WIDTH, 16., content)
}
