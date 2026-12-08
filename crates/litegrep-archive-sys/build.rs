use std::{env, fs::File, path::PathBuf};

#[cfg(windows)]
fn visual_studio_cmake() -> Option<PathBuf> {
    let program_files = env::var_os("ProgramFiles(x86)").or_else(|| env::var_os("ProgramFiles"))?;
    let vswhere =
        PathBuf::from(program_files).join("Microsoft Visual Studio/Installer/vswhere.exe");
    let result = std::process::Command::new(vswhere)
        .args([
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.CMake.Project",
            "-find",
            r"Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe",
            "-utf8",
        ])
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    String::from_utf8(result.stdout)
        .ok()?
        .lines()
        .map(|line| PathBuf::from(line.trim()))
        .find(|path| path.is_file())
}

#[cfg(windows)]
fn configure_cmake() {
    println!("cargo:rerun-if-env-changed=CMAKE");
    println!("cargo:rerun-if-env-changed=PATH");
    let cmake_on_path = env::var_os("PATH")
        .is_some_and(|path| env::split_paths(&path).any(|dir| dir.join("cmake.exe").is_file()));
    if env::var_os("CMAKE").is_none() && !cmake_on_path {
        if let Some(cmake) = visual_studio_cmake() {
            env::set_var("CMAKE", cmake);
        }
    }
}

fn main() {
    let archive = "../../native/vendor/libarchive-3.8.2.tar.gz";
    println!("cargo:rerun-if-changed={archive}");
    use sha2::{Digest, Sha256};
    const LOCK: &str = include_str!("../../native/libarchive.lock");
    let digest = format!("{:x}", Sha256::digest(std::fs::read(archive).unwrap()));
    assert!(
        LOCK.lines().any(|s| s == format!("sha256 = \"{digest}\"")),
        "libarchive source digest mismatch"
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    tar::Archive::new(flate2::read::GzDecoder::new(File::open(archive).unwrap()))
        .unpack(&out)
        .unwrap();
    #[cfg(windows)]
    configure_cmake();
    let mut config = cmake::Config::new(out.join("libarchive-3.8.2"));
    for option in [
        "BUILD_SHARED_LIBS",
        "ENABLE_TEST",
        "ENABLE_TAR",
        "ENABLE_CPIO",
        "ENABLE_CAT",
        "ENABLE_UNZIP",
        "ENABLE_OPENSSL",
        "ENABLE_LIBB2",
        "ENABLE_LZ4",
        "ENABLE_LZMA",
        "ENABLE_ZSTD",
        "ENABLE_ZLIB",
        "ENABLE_BZip2",
        "ENABLE_LIBXML2",
        "ENABLE_EXPAT",
        "ENABLE_PCREPOSIX",
        "ENABLE_PCRE2POSIX",
        "ENABLE_XATTR",
        "ENABLE_ACL",
        "ENABLE_ICONV",
        "ENABLE_CNG",
    ] {
        config.define(option, "OFF");
    }
    let dst = config.define("CMAKE_INSTALL_LIBDIR", "lib").build();
    println!(
        "cargo:rustc-link-search=native={}",
        dst.join("lib").display()
    );
    println!("cargo:rustc-link-lib=static=archive");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        println!("cargo:rustc-link-lib=bcrypt");
    }
}
