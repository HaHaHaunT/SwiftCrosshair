fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    winresource::WindowsResource::new()
        .set_icon("assets/app.ico")
        .set_manifest_file("assets/app.manifest")
        .set("ProductName", "SwiftCrosshair")
        .set("FileDescription", "SwiftCrosshair — crosshair editor")
        .set("LegalCopyright", "Copyright (c) 2026 HaunTed")
        .compile()
        .expect("Windows resources must compile");
}
