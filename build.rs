use std::{env, fs, io::Cursor, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=images");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let logo = image::open("images/CacheVoid.png").expect("images/CacheVoid.png");
    let mut ico = vec![0, 0, 1, 0, 5, 0];
    let mut data = Vec::new();
    for size in [16u32, 32, 48, 128, 256] {
        let img = logo.resize_exact(size, size, image::imageops::FilterType::Lanczos3);
        if size == 128 {
            fs::write(out.join("logo.rgba"), img.to_rgba8().into_raw()).unwrap();
        }
        let mut png = Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let png = png.into_inner();
        ico.extend([size as u8, size as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend((86 + data.len() as u32).to_le_bytes());
        data.extend(png);
    }
    ico.extend(data);
    fs::write(out.join("app.ico"), ico).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let parts = version.replace('.', ",");
    fs::write(
        out.join("app.rc"),
        format!(
            r#"1 ICON "app.ico"
1 VERSIONINFO
FILEVERSION {parts},0
PRODUCTVERSION {parts},0
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "CacheVoid\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "OriginalFilename", "CacheVoid.exe\0"
      VALUE "ProductName", "CacheVoid\0"
      VALUE "ProductVersion", "{version}\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
        ),
    )
    .unwrap();
    let bin = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = fs::read_dir(bin)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    let status = Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "app.rc"])
        .status()
        .expect("Windows SDK rc.exe");
    assert!(status.success());
    println!(
        "cargo:rustc-link-arg-bin=cachevoid={}",
        out.join("app.res").display()
    );
}
