use gpui_kit::{prelude::*, *};
use gpui_kit_material::prelude::*;

use crate::ui::*;

/// The voice assistant: a shape that moves with the voice, over what is being said.
pub fn panel(ui: &Ui) -> Div {
    column()
        .size_full()
        .items_center()
        .p(rem(16.))
        .child(
            row()
                .w_full()
                .flex_shrink_0()
                .child(
                    text(TypeRole::TitleLarge, ColorRole::ON_SURFACE, "Assistant")
                        .flex_1()
                        .pl(rem(8.)),
                )
                .child(
                    IconButton::new("close-assistant", icon("close"), "Close")
                        .on_click(ui.act(|app, _, _| app.assistant_open = false)),
                ),
        )
        .child(
            column()
                .flex_1()
                .min_h_0()
                .w_full()
                .items_center()
                .justify_center()
                .gap(rem(24.))
                .child(
                    div()
                        .relative()
                        .size(rem(160.))
                        .child(
                            MaterialShape::new("voice", ShapeKind::Cookie9Sided)
                                .size(160.)
                                .color(ColorRole::PRIMARY),
                        )
                        .child(row().absolute().inset_0().justify_center().child(glyph(
                            icon("mic"),
                            56.,
                            ColorRole::ON_PRIMARY,
                        ))),
                )
                .child(text(
                    TypeRole::LabelLarge,
                    ColorRole::ON_SURFACE_VARIANT,
                    "Listening…",
                ))
                .child(
                    text(
                        TypeRole::HeadlineSmall,
                        ColorRole::ON_SURFACE,
                        "Here is an example answer from the assistant.",
                    )
                    .px(rem(8.))
                    .text_center(),
                ),
        )
}
