//! How far something that is saved to the computer has come.

use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use super::*;
use crate::media::Media;

fn ring(id: impl Into<ElementId>, progress: f32, side: f32) -> CircularProgress {
    let ring = CircularProgress::new(
        (id.into(), "download"),
        texts::download_notification_progress(),
    );
    ring.wavy().size(side).value(Some(progress))
}

/// A ring that fills up, `side` dp large, with the percentage inside in the color of the text around
/// it.
fn full_ring(item: &Item, progress: f32, side: f32) -> Div {
    let percent = (progress * 100.) as u32;
    // The largest that has room for three digits
    let role = if side < ROW_COVER {
        TypeRole::LabelSmall
    } else {
        TypeRole::LabelMedium
    };
    row()
        .relative()
        .size(rem(side))
        .flex_shrink_0()
        .justify_center()
        .child(
            div()
                .absolute()
                .inset_0()
                .child(ring(item.id(), progress, side)),
        )
        .child(type_role(div(), role).child(texts::percent(percent.to_string())))
}

/// What the cover of `item`, with corners of `corner` dp, is covered with while it is saved.
pub fn saving_overlay(ui: &Ui, item: &Item, corner: f32) -> Option<Div> {
    let progress = ui.downloads.progress(item.media())?;
    let ring = full_ring(item, progress, ROW_COVER);
    Some(shade(corner).text_color(white()).child(ring))
}

/// The shaped cover of `item`, or how far it has come while it is saved.
pub fn song_cover(ui: &Ui, item: &Item, side: f32) -> Div {
    let media = item.media();
    match ui.downloads.progress(media) {
        Some(progress) => full_ring(item, progress, side).text_color(color(ColorRole::PRIMARY)),
        None => shaped(media, side),
    }
}

/// `button`, in a ring that fills up while `media` is saved.
pub fn ringed(ui: &Ui, media: &Media, button: impl IntoElement) -> Div {
    const SIDE: f32 = 40.;
    let progress = ui.downloads.progress(media);
    row()
        .relative()
        .justify_center()
        .child(button)
        // Over the button, which may have a colour of its own.
        .children(progress.map(|progress| {
            row()
                .absolute()
                .inset_0()
                .justify_center()
                .child(ring("button", progress, SIDE))
        }))
}
