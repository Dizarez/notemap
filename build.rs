//! Встраивает `assets/icon.ico` в Windows-исполняемый файл (`notemap.exe`).

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/notemap.rc");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "gnu" {
        let obj = out_dir.join("notemap_res.o");
        let windres = ["x86_64-w64-mingw32-windres", "windres"]
            .into_iter()
            .find(|cmd| {
                Command::new(cmd)
                    .args(["-I", "assets", "assets/notemap.rc", "-O", "coff", "-o"])
                    .arg(&obj)
                    .status()
                    .is_ok_and(|s| s.success())
            });
        if windres.is_some() {
            println!("cargo:rustc-link-arg={}", obj.display());
        } else {
            println!("cargo:warning=windres not found; Windows .exe icon was not embedded");
        }
    } else if target_env == "msvc" {
        let res = out_dir.join("notemap_res.res");
        if Command::new("rc.exe")
            .args(["/fo"])
            .arg(&res)
            .arg("assets/notemap.rc")
            .status()
            .is_ok_and(|s| s.success())
        {
            println!("cargo:rustc-link-arg={}", res.display());
        } else {
            println!("cargo:warning=rc.exe not found; Windows .exe icon was not embedded");
        }
    }
}
