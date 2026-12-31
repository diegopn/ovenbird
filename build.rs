use std::process::Command;

fn main() {
    windows_icon();
    icon_resources();
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");

    let output = Command::new("pkg-config")
        .args(["--variable=libdir", "libpanel-1"])
        .output()
        .expect("failed to run pkg-config for libpanel-1");

    if !output.status.success() {
        panic!(
            "pkg-config could not locate libpanel-1: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }

    println!(
        "cargo:rustc-link-search=native={}",
        String::from_utf8_lossy(&output.stdout).trim()
    );
}

fn icon_resources() {
    use std::path::PathBuf;

    let root =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("missing manifest directory"));
    let icons = root.join("data/icons/fallback");
    let manifest = icons.join("icons.gresource.xml");
    let output = PathBuf::from(std::env::var_os("OUT_DIR").expect("missing output directory"))
        .join("ovenbird-icons.gresource");
    println!("cargo:rerun-if-changed={}", icons.display());
    for icon in [
        "io.github.diegopn.ovenbird.svg",
        "io.github.diegopn.ovenbird-symbolic.svg",
    ] {
        println!(
            "cargo:rerun-if-changed={}",
            root.join("data").join(icon).display()
        );
    }
    let status = Command::new("glib-compile-resources")
        .arg("--sourcedir")
        .arg(&icons)
        .arg("--sourcedir")
        .arg(root.join("data"))
        .arg("--target")
        .arg(output)
        .arg(manifest)
        .status()
        .expect("glib-compile-resources is required to build the icon resources");
    assert!(status.success(), "could not compile the icon resources");
}

fn windows_icon() {
    use std::{env, fs, path::PathBuf};

    println!("cargo:rerun-if-changed=data/branding/ovenbird.ico");
    println!("cargo:rerun-if-changed=packaging/desktop/version.rc");
    println!("cargo:rerun-if-env-changed=WINDRES");
    if env::var("CARGO_CFG_TARGET_OS").ok().as_deref() != Some("windows")
        || env::var("CARGO_CFG_TARGET_ENV").ok().as_deref() != Some("gnu")
    {
        return;
    }

    let root =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("missing manifest directory"));
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("missing output directory"));
    let icon = root.join("data/branding/ovenbird.ico");
    let icon_path = icon.to_string_lossy().replace('\\', "\\\\");
    let resource = out.join("ovenbird-icon.rc");
    let object = out.join("ovenbird-icon.o");
    let version = env!("CARGO_PKG_VERSION");
    let numeric_version = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let contents = format!(
        "#define OVENBIRD_VERSION {numeric_version}\n\
         #define OVENBIRD_VERSION_STRING \"{version}\\0\"\n\
         1 ICON \"{icon_path}\"\n{}",
        include_str!("packaging/desktop/version.rc")
    );
    fs::write(&resource, contents).expect("write Windows resources");
    let windres = env::var_os("WINDRES").unwrap_or_else(|| "windres".into());
    let status = Command::new(windres)
        .arg("-i")
        .arg(&resource)
        .arg("-o")
        .arg(&object)
        .status()
        .expect("run windres to compile the Windows resources");
    assert!(
        status.success(),
        "windres failed to compile the Windows resources"
    );
    println!("cargo:rustc-link-arg-bins={}", object.display());
}
