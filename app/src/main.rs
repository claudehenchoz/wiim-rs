//! wiim-rs: a fast desktop controller for WiiM / LinkPlay devices.

mod app;
mod eq;
mod settings;
mod view;

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .init();

    iced::application(app::App::boot, app::App::update, view::view)
        .title(app::App::title)
        .subscription(app::App::subscription)
        .theme(app::App::theme)
        .window_size((980.0, 640.0))
        .centered()
        .run()
}
