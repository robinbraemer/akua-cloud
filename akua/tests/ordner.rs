//! There is another program called `akua`, and it keeps its things in `~/.config/akua`. The two must never meet.
use std::{
    fs,
    process::{Command, Stdio},
};

#[test]
fn the_folder_of_the_other_akua_stays_as_it_is() {
    let home = tempfile::tempdir().unwrap();
    let (theirs, ours) = (home.path().join(".config/akua"), home.path().join(".config/akua-cloud"));
    let akua = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_akua")).args(arguments).env("HOME", home.path()).env_remove("AKUA_HOME").current_dir(home.path()).stdin(Stdio::null()).output().unwrap()
    };
    // Whoever does not have it does not get it.
    assert!(akua(&[]).status.success());
    assert!(ours.join("key").exists() && !theirs.exists());

    // Whoever has it keeps it, even with files that are called like ours.
    fs::create_dir(&theirs).unwrap();
    for name in ["key", "servers", "config.json"] {
        fs::write(theirs.join(name), "fremd").unwrap();
    }
    for arguments in [&[][..], &["down"], &["open", "--no-browser"]] {
        akua(arguments);
    }
    let mut names: Vec<_> = fs::read_dir(&theirs).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["config.json", "key", "servers"]);
    assert!(names.iter().all(|name| fs::read_to_string(theirs.join(name)).unwrap() == "fremd"));
}
