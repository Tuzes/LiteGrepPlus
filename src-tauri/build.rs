fn main() {
    for file in [
        "index.html",
        "bridge.js",
        "scope.js",
        "layout.js",
        "settings.js",
        "guide.js",
        "keywords.js",
        "search.js",
        "results.js",
        "virtual-list.js",
        "source-view.js",
        "styles.css",
    ] {
        let path = std::path::Path::new("../ui").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        assert!(path.is_file(), "Missing frontend asset: {}", path.display());
    }
    tauri_build::build()
}
