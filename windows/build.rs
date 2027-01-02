//! Icon and version details, as shown by Explorer and the "Open with" list.

use winresource::{VersionInfo, WindowsResource};

fn main() {
    println!("cargo:rerun-if-changed=../Cargo.toml");
    println!("cargo:rerun-if-changed=mhtml.ico");
    println!("cargo:rerun-if-changed=app.manifest");
    let manifest = std::fs::read_to_string("../Cargo.toml").unwrap();
    let version = manifest
        .lines()
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
        .expect("version in ../Cargo.toml");
    let number = version
        .split(['.', '-'])
        .take(3)
        .fold(0, |n, part| n << 16 | part.parse::<u64>().unwrap())
        << 16;

    WindowsResource::new()
        .set_icon("mhtml.ico")
        .set_manifest_file("app.manifest")
        .set("ProductName", "mhtml")
        .set("FileDescription", "mhtml Markdown Reader")
        .set("LegalCopyright", "MIT License, Will 保哥")
        .set("FileVersion", version)
        .set("ProductVersion", version)
        .set_version_info(VersionInfo::FILEVERSION, number)
        .set_version_info(VersionInfo::PRODUCTVERSION, number)
        .compile()
        .unwrap();
}
