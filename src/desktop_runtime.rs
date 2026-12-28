//! Configure relocatable GTK bundles before initializing GTK or gettext.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn initialize() {
    let Ok(executable) = std::env::current_exe() else {
        return;
    };
    let Some(bin) = executable.parent() else {
        return;
    };
    #[cfg(target_os = "macos")]
    let root = bin.join("../Resources");
    #[cfg(target_os = "windows")]
    let root = bin.to_path_buf();

    let share = root.join("share");
    if !share.is_dir() {
        return;
    }
    for (key, path) in [
        (
            "OVENBIRD_TEMPLATE_DIR",
            share.join("io.github.diegopn.ovenbird/templates"),
        ),
        ("OVENBIRD_LOCALEDIR", share.join("locale")),
        ("GSETTINGS_SCHEMA_DIR", share.join("glib-2.0/schemas")),
        ("XDG_DATA_DIRS", share.clone()),
    ] {
        if std::env::var_os(key).is_none() {
            std::env::set_var(key, path);
        }
    }
    let cache_template = root.join("loaders.cache.in");
    if let Ok(template) = std::fs::read_to_string(cache_template) {
        let root_path = root;
        let content = template.replace("@BUNDLE@", &root_path.to_string_lossy().replace('\\', "/"));
        let cache = crate::storage::xdg_cache_home().join("ovenbird");
        if std::fs::create_dir_all(&cache).is_ok() {
            let file = cache.join(format!("loaders-{}.cache", std::process::id()));
            if std::fs::write(&file, content).is_ok() {
                std::env::set_var("GDK_PIXBUF_MODULE_FILE", file);
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn initialize() {}
