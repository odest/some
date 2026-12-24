//! Gives the Windows program its icon and the name the system shows for it, and the app its texts.

mod texts;

fn main() {
    println!("cargo::rerun-if-changed=build");
    println!("cargo::rerun-if-changed=assets/icon.ico");
    texts::write();
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        winresource::WindowsResource::new()
            // GPUI takes the window's icon from the resource with this number.
            .set_icon_with_id("assets/icon.ico", "1")
            .set("FileDescription", "Some")
            .set("ProductName", "Some")
            .compile()
            .expect("the icon is built into the program");
    }
}
