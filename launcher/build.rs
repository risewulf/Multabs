//! Gives the .exe its icon and its details.

fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("icons/icon.ico").set("ProductName", "Lanceur").set("FileDescription", "Lanceur");
        resource.compile().expect("the icon goes into the program");
    }
}
