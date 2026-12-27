use std::path::PathBuf;
use std::process::Command;

fn sdk_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(v) = std::env::var("WindowsSdkDir") {
        let p = PathBuf::from(v);
        if p.is_dir() {
            roots.push(p);
        }
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(v) = std::env::var(var) {
            let p = PathBuf::from(v).join("Windows Kits").join("10");
            if p.is_dir() && !roots.contains(&p) {
                roots.push(p);
            }
        }
    }
    let fallback = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10");
    if fallback.is_dir() && !roots.contains(&fallback) {
        roots.push(fallback);
    }
    roots
}

fn find_rc() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("RC") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    for kits in sdk_roots() {
        let bin = kits.join("bin");
        let mut versions: Vec<PathBuf> = std::fs::read_dir(bin)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join("x64").join("rc.exe").exists())
            .collect();
        versions.sort();
        if let Some(p) = versions.pop() {
            return Some(p.join("x64").join("rc.exe"));
        }
    }
    None
}

fn find_sdk_include() -> Option<PathBuf> {
    for kits in sdk_roots() {
        let inc = kits.join("Include");
        let mut versions: Vec<PathBuf> = std::fs::read_dir(&inc)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join("um").join("winver.h").exists())
            .collect();
        versions.sort();
        if let Some(p) = versions.pop() {
            return Some(p);
        }
    }
    None
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let rc_src = manifest.join("setup.rc");
    let ico = manifest.join("..").join("assets").join("app.ico");
    println!("cargo:rerun-if-changed={}", rc_src.display());
    println!("cargo:rerun-if-changed={}", ico.display());

    let Some(rc) = find_rc() else {
        panic!("rc.exe not found; set RC to the Windows SDK rc.exe path");
    };
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res = out_dir.join("setup.res");

    let inc = find_sdk_include().expect("Windows SDK include dir not found");
    let ver = &inc;

    let status = Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg("/I")
        .arg(ver.join("um"))
        .arg("/I")
        .arg(ver.join("shared"))
        .arg(&rc_src)
        .status()
        .expect("failed to run rc.exe");
    if !status.success() {
        panic!("rc.exe failed with {status}");
    }
    println!("cargo:rustc-link-arg={}", res.display());
}
