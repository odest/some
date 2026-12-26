#![windows_subsystem = "windows"]

mod actions;
mod app;
mod bench;
#[cfg(feature = "capture")]
mod capture;
mod controls;
mod deck;
mod details;
mod dimens;
mod downloads;
mod feeds;
mod film;
mod gather;
mod icu;
mod language;
mod library;
mod local;
mod logging;
mod media;
mod microphone;
mod pictures;
mod player;
mod queue;
mod recognition;
#[cfg(any(test, feature = "capture"))]
mod sample;
mod screens;
mod settings;
mod shell;
mod source;
mod subscriptions;
mod sync;
mod system;
mod theme;
mod tracks;
mod transfers;
mod ui;
mod updates;
mod views;
mod words;
mod zoom;

use std::borrow::Cow;

use gpui_base::LayoutDirection;
use gpui_kit::{prelude::*, *};
use gpui_kit_material::{components::title_bar_window_options, icons::Assets};
use some_core::Store;

#[cfg(not(feature = "capture"))]
use crate::source::Services;
use crate::{app::SomeApp, settings::Settings};

fn main() {
    // Pictures of the design say nothing of how the app does.
    logging::init((!cfg!(feature = "capture")).then(logging::file).flatten());
    #[cfg(not(feature = "capture"))]
    let services = Services::new();
    #[cfg(feature = "capture")]
    let services = capture::services();
    let stores = [services.store.clone(), services.cache.clone()];
    let library = services.library.clone();
    if services.saved.is_some() {
        std::thread::spawn(downloads::clear_parts);
    }
    let settings = Settings::new(&services.store);
    language::speak(settings.language);
    gpui_kit::application()
        .with_assets(Assets::new())
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            cx.text_system()
                .add_fonts(vec![
                    Cow::Borrowed(include_bytes!("../assets/fonts/Roboto-Regular.ttf")),
                    Cow::Borrowed(include_bytes!("../assets/fonts/Roboto-Medium.ttf")),
                    Cow::Borrowed(include_bytes!("../assets/fonts/Roboto-SemiBold.ttf")),
                ])
                .expect("the bundled fonts load");
            gpui_kit::init(cx);
            // It follows Windows' language, but the pages are only laid out from left to right.
            LayoutDirection::Ltr.set_global(cx);
            gpui_kit_material::init(cx);

            let window_size = size(px(1280.), px(840.));
            let mut options =
                title_bar_window_options("Some", px(dimens::TITLE_BAR), window_size, cx);
            options.window_min_size = Some(size(px(400.), px(480.)));

            let opened = gpui_kit::open_window(options, cx, move |window, cx| {
                theme::init(settings.theme, cx);
                let app = cx.new(|cx| SomeApp::new(services, window, cx));
                #[cfg(feature = "capture")]
                capture::run(&app, window, cx);
                app
            });
            cx.spawn(async move |_| -> Result<()> {
                opened.await?;
                Ok(())
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
    stores.iter().for_each(Store::flush);
    library.flush();
}
