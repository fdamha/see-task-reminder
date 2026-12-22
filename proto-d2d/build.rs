//! Embeds the icon and the version info into the exe. Windows shows FileDescription as the
//! app's name in notifications and in Task Manager.

fn main() {
    println!("cargo:rerun-if-changed=see.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    winresource::WindowsResource::new()
        .set_icon("see.ico")
        .set("FileDescription", "See")
        .set("ProductName", "See")
        .compile()
        .expect("embed icon and version info");
}
