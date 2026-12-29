//! `AKUA_CELLO` names our cello for the machine we build for, packed with gzip. It travels inside `akua`.
fn main() {
    println!("cargo:rerun-if-env-changed=AKUA_CELLO");
    println!("cargo:rustc-check-cfg=cfg(with_cello)");
    if std::env::var_os("AKUA_CELLO").is_some() {
        println!("cargo:rustc-cfg=with_cello");
    } else if std::env::var("PROFILE").is_ok_and(|profile| profile == "release") {
        panic!("AKUA_CELLO nennt cello für diese Maschine, gepackt mit gzip. Siehe scripts/build.sh");
    }
}
