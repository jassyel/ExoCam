use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/exocam.rc");
    println!("cargo:rerun-if-changed=assets/exocam_icon.ico");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res = out_dir.join("exocam.res");

    let mut rc_exe = PathBuf::from("rc.exe");
    if let Ok(entries) = std::fs::read_dir(r"C:\Program Files (x86)\Windows Kits\10\bin") {
        let mut versions: Vec<_> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.exists())
            .collect();
        versions.sort();
        if let Some(latest) = versions.last() {
            rc_exe = latest.clone();
        }
    }

    if let Ok(status) = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("assets/exocam.rc")
        .status()
    {
        if status.success() && res.exists() {
            println!("cargo:rustc-link-arg-bins={}", res.display());
        }
    }
}
