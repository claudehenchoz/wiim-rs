//! Gives `wiim-rs.exe` its icon (Windows only; other platforms take the icon from their
//! app bundle or desktop file, and the window icon is set at run time in `main.rs`).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon/icon.ico");
    #[cfg(windows)]
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        // Drawn by assets/icon/make_icon.py.
        winresource::WindowsResource::new()
            .set_icon("assets/icon/icon.ico")
            .compile()
            .expect("embed the icon in wiim-rs.exe");
    }
}
