//! With the `static` feature: compile the mimicrec shim and link it and a
//! static FFmpeg build (with libx264) straight into the program, as the
//! release builds do (`.github/workflows/build.yml`; the libraries come from
//! `ffmpeg-prebuilt.yml`). Without the feature this script does nothing and
//! the library is loaded at run time (`tools/build-mimicrec.sh`).
//!
//! `MIMIC_FFMPEG_PREFIX`: the FFmpeg build's prefix (`include/`, `lib/` with
//! `libavcodec.a` … and `lib/pkgconfig`). The libraries to link are asked
//! of `pkg-config --static` in that prefix, as the go64u project's build
//! does; without pkg-config the six libraries themselves are linked.
//! `MIMIC_FFMPEG_EXTRA_LIBS`: more library names, separated by spaces.
//!
//! On Windows the FFmpeg build is MinGW's, so the program must be built for
//! `x86_64-pc-windows-gnu` with that MinGW's gcc on the PATH.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const FFMPEG_LIBS: [&str; 5] = [
    "libavformat",
    "libavcodec",
    "libswscale",
    "libswresample",
    "libavutil",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=shim/mimicrec.c");
    println!("cargo:rerun-if-env-changed=MIMIC_FFMPEG_PREFIX");
    println!("cargo:rerun-if-env-changed=MIMIC_FFMPEG_EXTRA_LIBS");
    if env::var_os("CARGO_FEATURE_STATIC").is_none() {
        return;
    }
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" && target_env == "msvc" {
        fail(
            "the `static` feature links MinGW-built FFmpeg libraries: build for \
             --target x86_64-pc-windows-gnu (or leave the feature out and use mimicrec.dll)",
        );
    }
    let Some(prefix) = env::var_os("MIMIC_FFMPEG_PREFIX").map(PathBuf::from) else {
        fail("the `static` feature needs MIMIC_FFMPEG_PREFIX (a static FFmpeg build's prefix)");
    };
    let lib_dir = prefix.join("lib");
    if !lib_dir.join("libavcodec.a").exists() {
        fail(&format!(
            "no libavcodec.a in {} (MIMIC_FFMPEG_PREFIX)",
            lib_dir.display()
        ));
    }

    cc::Build::new()
        .file("shim/mimicrec.c")
        .include(prefix.join("include"))
        .define("MIMICREC_STATIC", None)
        .warnings(false)
        .compile("mimicrec");

    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    let mut seen = Vec::new();
    match pkg_config(&lib_dir) {
        Some(flags) => link_flags(&flags, &lib_dir, &mut seen),
        None => {
            println!("cargo:warning=pkg-config not usable: linking the FFmpeg libraries only");
            for name in [
                "avformat",
                "avcodec",
                "swscale",
                "swresample",
                "avutil",
                "x264",
            ] {
                link(name, &lib_dir, &mut seen);
            }
        }
    }
    // What FFmpeg pulls in besides (the go64u build's lists).
    let system: &[&str] = match target_os.as_str() {
        "windows" => &[
            "ws2_32", "bcrypt", "ole32", "secur32", "strmiids", "uuid", "user32",
        ],
        "macos" => &[],
        _ => &["m", "z", "dl", "pthread"],
    };
    for name in system {
        link(name, &lib_dir, &mut seen);
    }
    if target_os == "macos" {
        for f in [
            "VideoToolbox",
            "CoreMedia",
            "CoreVideo",
            "CoreFoundation",
            "AudioToolbox",
            "Security",
            "AVFoundation",
            "CoreServices",
        ] {
            println!("cargo:rustc-link-lib=framework={f}");
        }
    }
    if let Ok(extra) = env::var("MIMIC_FFMPEG_EXTRA_LIBS") {
        for name in extra.split_whitespace() {
            link(name, &lib_dir, &mut seen);
        }
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("mimic-record: {msg}");
    std::process::exit(1);
}

/// `pkg-config --static --libs` for the FFmpeg libraries of this prefix.
fn pkg_config(lib_dir: &Path) -> Option<String> {
    let out = Command::new(env::var("PKG_CONFIG").unwrap_or_else(|_| "pkg-config".into()))
        .args(["--static", "--libs"])
        .args(FFMPEG_LIBS)
        .env("PKG_CONFIG_PATH", lib_dir.join("pkgconfig"))
        // The prefix's own files only: a system FFmpeg must not answer.
        .env("PKG_CONFIG_LIBDIR", lib_dir.join("pkgconfig"))
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Turn linker flags (`-L`, `-l`, `-framework`, `-pthread`) into cargo's
/// directives; anything else is left out.
fn link_flags(flags: &str, lib_dir: &Path, seen: &mut Vec<String>) {
    let mut words = flags.split_whitespace();
    while let Some(w) = words.next() {
        if let Some(dir) = w.strip_prefix("-L") {
            if !dir.is_empty() {
                println!("cargo:rustc-link-search=native={dir}");
            }
        } else if let Some(name) = w.strip_prefix("-l") {
            link(name, lib_dir, seen);
        } else if w == "-framework" {
            if let Some(f) = words.next() {
                println!("cargo:rustc-link-lib=framework={f}");
            }
        } else if w == "-pthread" {
            link("pthread", lib_dir, seen);
        }
    }
}

/// Link a library once: statically when the prefix holds it, else as the
/// linker finds it. On Windows those others are linked statically too
/// (MinGW's zlib, bzip2, iconv … and the system's import libraries, all
/// `lib*.a` there), so that the program needs no MinGW DLL at run time —
/// what `-extldflags -static` does in the go64u build. `-bundle`: the
/// linker finds them in its own folders at the program's link.
fn link(name: &str, lib_dir: &Path, seen: &mut Vec<String>) {
    if seen.iter().any(|s| s == name) {
        return;
    }
    seen.push(name.to_string());
    let windows = env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    if lib_dir.join(format!("lib{name}.a")).exists() {
        println!("cargo:rustc-link-lib=static={name}");
    } else if windows {
        println!("cargo:rustc-link-lib=static:-bundle={name}");
    } else {
        println!("cargo:rustc-link-lib={name}");
    }
}
