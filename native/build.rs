fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=ui/main.slint");
    slint_build::compile("ui/main.slint").unwrap();
    tauri_winres::WindowsResource::new()
        .set_icon_with_id("icon.ico", "1")
        .set("ProductName", "Luma")
        .set("FileDescription", "Luma")
        .set("OriginalFilename", "Luma.exe")
        .compile()
        .unwrap();
}
