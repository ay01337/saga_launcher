//! Windows: gives the .exe its icon (all sizes, made from assets/saga-icon.png) and the
//! version details Explorer shows under Properties.

fn main() {
    // tests live in src/tests, which is local only. no folder, no tests.
    println!("cargo:rustc-check-cfg=cfg(local_tests)");
    println!("cargo:rerun-if-changed=src/tests");
    if std::path::Path::new("src/tests").is_dir() {
        println!("cargo:rustc-cfg=local_tests");
    }
    println!("cargo:rerun-if-changed=assets/saga-icon.png");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());

    // Multi-size .ico, each size resampled from the 256 px icon.
    let src = image::open("assets/saga-icon.png").expect("assets/saga-icon.png").to_rgba8();
    let mut frames = Vec::new();
    for size in [16u32, 20, 24, 32, 40, 48, 64, 128, 256] {
        let img = if size == src.width() {
            src.clone()
        } else {
            image::imageops::resize(&src, size, size, image::imageops::FilterType::Lanczos3)
        };
        frames.push(image::codecs::ico::IcoFrame::as_png(img.as_raw(), size, size, image::ExtendedColorType::Rgba8).unwrap());
    }
    let ico = out.join("saga.ico");
    image::codecs::ico::IcoEncoder::new(std::fs::File::create(&ico).unwrap()).encode_images(&frames).unwrap();

    let ver = std::env::var("CARGO_PKG_VERSION").unwrap();
    let mut parts: Vec<u16> = ver.split(['.', '-']).filter_map(|p| p.parse().ok()).collect();
    parts.resize(4, 0);
    let nums = parts.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",");
    let rc = format!(
        r#"1 ICON "{ico}"
1 VERSIONINFO
FILEVERSION {nums}
PRODUCTVERSION {nums}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Saga Launcher"
      VALUE "FileDescription", "Saga Launcher"
      VALUE "FileVersion", "{ver}"
      VALUE "InternalName", "saga-launcher"
      VALUE "OriginalFilename", "saga-launcher.exe"
      VALUE "ProductName", "Saga Launcher"
      VALUE "ProductVersion", "{ver}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        ico = ico.display().to_string().replace('\\', "\\\\"),
    );
    let rc_path = out.join("saga.rc");
    std::fs::write(&rc_path, rc).unwrap();
    embed_resource::compile(&rc_path, embed_resource::NONE).manifest_optional().unwrap();
}
