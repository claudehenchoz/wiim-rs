//! wiim-rs: a fast desktop controller for WiiM / LinkPlay devices.
//!
//! Flags (for design work):
//! - `--screen <screen>` opens on a screen: `now-playing`, `sound`, `settings`, `rooms`,
//!   `compact` or `gallery`.
//! - `--screenshot <screen>` renders that screen, saves `target/screens/<screen>.png` and exits.
//! - `--demo` shows built-in sample rooms instead of real devices (screenshots of device
//!   screens always use them).
//! - `--live` makes a screenshot use the real devices instead of the sample rooms (the
//!   image then holds private names and addresses: keep it out of the repo).
//! - `--size WxH` sets the window size (e.g. to check the narrow layout).
//! - `WIIM_RS_RENDERER=gpu` draws with the GPU instead of the software renderer.
//! - `WIIM_RS_TIMING=1` prints start-up milestones to stderr.
//! - `--dark` / `--light` force the theme (otherwise it follows the OS; screenshots default
//!   to light).

// A GUI program on Windows: without this, starting it opens a console window as well.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod alarms;
mod app;
mod bluetooth;
mod compact;
mod demo;
mod eq;
mod fmt;
mod gallery;
mod library;
mod now_playing;
mod prefs;
mod presets;
mod queue;
mod rooms;
mod settings;
// The design system is ahead of the screens: some tokens and styles have no user yet.
#[allow(dead_code)]
mod theme;
mod timing;
mod view;

use app::{Options, Screen};

fn usage() -> ! {
    eprintln!(
        "usage: wiim-rs [--screen <screen> | --screenshot <screen>] [--demo | --live] [--size WxH] [--dark | --light]\n\
         screens: now-playing, sound, settings, rooms, compact, gallery"
    );
    std::process::exit(2)
}

fn parse_args() -> Options {
    let mut opts = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--screen" | "--screenshot" => {
                let name = args.next().unwrap_or_else(|| usage());
                let screen = Screen::parse(&name).unwrap_or_else(|| usage());
                opts.screen = Some(screen);
                opts.screenshot = a == "--screenshot";
            }
            "--demo" => opts.demo = true,
            "--live" => opts.live = true,
            "--size" => {
                let v = args.next().unwrap_or_else(|| usage());
                let (w, h) = v.split_once('x').unwrap_or_else(|| usage());
                match (w.parse::<f32>(), h.parse::<f32>()) {
                    (Ok(w), Ok(h)) if w > 0.0 && h > 0.0 => opts.size = Some((w, h)),
                    _ => usage(),
                }
            }
            "--dark" => opts.mode = Some(theme::Mode::Dark),
            "--light" => opts.mode = Some(theme::Mode::Light),
            "-h" | "--help" => usage(),
            _ => usage(),
        }
    }
    if opts.screenshot && opts.mode.is_none() {
        opts.mode = Some(theme::Mode::Light);
    }
    opts
}

/// Draw with the software renderer unless told otherwise.
///
/// Setting up the GPU renderer takes most of a second before the first frame (about 770 ms
/// against 85 ms, measured with `WIIM_RS_TIMING=1`), and this interface is flat colour and
/// text that the software renderer draws the same. `WIIM_RS_RENDERER=gpu` (or iced's own
/// `ICED_BACKEND`) chooses the GPU renderer.
fn choose_renderer() {
    if std::env::var_os("ICED_BACKEND").is_some() {
        return;
    }
    let backend = match std::env::var("WIIM_RS_RENDERER").as_deref() {
        Ok("gpu") => "wgpu",
        _ => "tiny-skia",
    };
    // SAFETY: called first thing in `main`, before any other thread exists.
    unsafe { std::env::set_var("ICED_BACKEND", backend) };
}

/// Write to the terminal the program was started from, if there is one.
///
/// A Windows GUI program has no console of its own, so `--help`, the timing marks and the
/// log would go nowhere. Started from Explorer there is no parent console and this does
/// nothing.
#[cfg(windows)]
fn attach_parent_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // SAFETY: a plain Win32 call with no pointers; failure (no parent console) is fine.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

#[cfg(not(windows))]
fn attach_parent_console() {}

/// The window's icon (title bar, and the task bar where the system has no other source).
/// Windows scales it to title-bar size, so it gets the drawing made for small sizes; the
/// task bar there uses the icon `build.rs` puts in the exe.
fn window_icon() -> Option<iced::window::Icon> {
    #[cfg(windows)]
    const PNG: &[u8] = include_bytes!("../assets/icon/icon-32.png");
    #[cfg(not(windows))]
    const PNG: &[u8] = include_bytes!("../assets/icon/icon-256.png");
    iced::window::icon::from_file_data(PNG, None).ok()
}

fn main() -> iced::Result {
    attach_parent_console();
    timing::start();
    choose_renderer();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .init();

    let opts = parse_args();
    let size = opts.size.unwrap_or(match opts.screen {
        // Two reference-sized pages side by side.
        Some(Screen::Gallery) => (gallery::PAGE.0 * 2.0, gallery::PAGE.1),
        Some(Screen::Compact) => theme::tokens::dim::WINDOW_COMPACT,
        _ => theme::tokens::dim::WINDOW,
    });

    timing::mark("arguments parsed");
    let mut application =
        iced::application(move || app::App::boot(opts), app::App::update, view::view)
            .title(app::App::title)
            .subscription(app::App::subscription)
            .theme(app::App::theme)
            .window(iced::window::Settings {
                size: size.into(),
                min_size: Some(theme::tokens::dim::WINDOW_MIN.into()),
                position: iced::window::Position::Centered,
                icon: window_icon(),
                ..Default::default()
            });
    for font in theme::FONTS {
        application = application.font(font);
    }
    application
        .font(theme::icon::FONT_BYTES)
        .default_font(theme::INTER)
        .run()
}
