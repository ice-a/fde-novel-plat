fn main() {
    #[cfg(windows)]
    tauri_winres::WindowsResource::new()
        .set_icon("inkcase.ico")
        .set("ProductName", "墨案 InkCase")
        .set("FileDescription", "墨案 InkCase · 本地小说工作台")
        .compile()
        .expect("Windows icon");
}
