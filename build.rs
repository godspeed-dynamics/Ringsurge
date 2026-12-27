fn main() {
    println!("cargo:rerun-if-changed=art/ringsurge.ico");
    // the icon of the .exe; only when building on Windows
    #[cfg(windows)]
    winresource::WindowsResource::new().set_icon("art/ringsurge.ico").set("ProductName", "Ringsurge").set("FileDescription", "Ringsurge music visualiser").compile().expect("icon");
}
