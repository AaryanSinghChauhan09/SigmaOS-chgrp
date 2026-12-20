// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for the SigmaOS chgrp port — unit coverage of
//! parse_group plus binary-level differential checks against GNU chgrp
//! where deterministic.

use pretty_assertions::assert_eq;
use sigmaos_chgrp::{parse_group, GroupSpec};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sigchgrp-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

// ---------- unit ----------

#[test]
fn group_spec_numeric_name_and_invalid() {
    match parse_group(b"0") {
        GroupSpec::Ok(g) => assert_eq!(g, 0),
        _ => panic!("expected Ok"),
    }
    match parse_group(b"root") {
        GroupSpec::Ok(g) => assert_eq!(g, 0),
        _ => panic!("expected Ok"),
    }
    match parse_group(b"nosuchgroupxyz") {
        GroupSpec::Invalid => {}
        _ => panic!("expected Invalid"),
    }
    match parse_group(b"") {
        GroupSpec::Ok(g) => assert_eq!(g, u32::MAX),
        _ => panic!("expected Ok(GID_NONE)"),
    }
    // Overflow and junk rejected.
    assert!(matches!(
        parse_group(b"99999999999999999999"),
        GroupSpec::Invalid
    ));
    assert!(matches!(parse_group(b"12x"), GroupSpec::Invalid));
}

// ---------- binary differential ----------

fn run_with(dir: &Path, sig: bool, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
    // argv[0] must be literally "chgrp" for both: invoke via PATH.
    let o = Command::new("chgrp")
        .args(args)
        .current_dir(dir)
        .env(
            "PATH",
            if sig {
                format!(
                    "{}:{}",
                    Path::new(env!("CARGO_BIN_EXE_chgrp"))
                        .parent()
                        .unwrap()
                        .display(),
                    std::env::var("PATH").unwrap_or_default()
                )
            } else {
                format!("/usr/bin:{}", std::env::var("PATH").unwrap_or_default())
            },
        )
        .output()
        .unwrap();
    (o.stdout, o.stderr, o.status.code().unwrap_or(-1))
}

/// (relpath, uid, gid, mode, symlink-target-or-empty)
fn snapshot(dir: &Path) -> Vec<(String, u32, u32, u32, String)> {
    fn walk(dir: &Path, prefix: &str, v: &mut Vec<(String, u32, u32, u32, String)>) {
        for e in fs::read_dir(dir).unwrap() {
            let e = e.unwrap();
            let p = e.path();
            let rel = format!("{}/{}", prefix, e.file_name().to_string_lossy());
            let ft = e.file_type().unwrap();
            if ft.is_symlink() {
                v.push((
                    rel,
                    0,
                    0,
                    0,
                    fs::read_link(&p).unwrap().to_string_lossy().into_owned(),
                ));
            } else {
                let m = e.metadata().unwrap();
                v.push((
                    rel.clone(),
                    m.uid(),
                    m.gid(),
                    m.mode() & 0o7777,
                    String::new(),
                ));
                if ft.is_dir() {
                    walk(&p, &rel, v);
                }
            }
        }
    }
    let mut v = Vec::new();
    walk(dir, "", &mut v);
    v.sort();
    v
}

fn seed(dir: &Path) {
    fs::create_dir_all(dir.join("tree/sub/deep")).unwrap();
    for f in ["tree/f1", "tree/sub/f2", "tree/sub/deep/f3"] {
        fs::write(dir.join(f), b"x").unwrap();
    }
    std::os::unix::fs::symlink("f1", dir.join("tree/link")).unwrap();
    std::os::unix::fs::symlink("/nonexistent", dir.join("tree/dangle")).unwrap();
    std::os::unix::fs::symlink("sub", dir.join("tree/slinkdir")).unwrap();
}

fn assert_same(tag: &str, args: &[&str]) {
    let base = tmpdir(tag);
    let g = base.join("g");
    let s = base.join("s");
    fs::create_dir_all(&g).unwrap();
    fs::create_dir_all(&s).unwrap();
    seed(&g);
    seed(&s);

    let (go, ge, grc) = run_with(&g, false, args);
    let (so, se, src) = run_with(&s, true, args);

    assert_eq!(go, so, "stdout diff for {:?} ({})", args, tag);
    assert_eq!(ge, se, "stderr diff for {:?} ({})", args, tag);
    assert_eq!(grc, src, "rc diff for {:?} ({})", args, tag);
    assert_eq!(snapshot(&g), snapshot(&s), "fs diff for {:?}", args);

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn nonroot_chgrp_to_other_group_fails() {
    assert_same("eperm", &["root", "tree/f1"]);
    assert_same("eperm-c", &["-c", "root", "tree/f1"]);
    assert_same("eperm-v", &["-v", "root", "tree/f1"]);
    assert_same("eperm-rec", &["-R", "root", "tree"]);
    assert_same("eperm-h", &["-h", "root", "tree/link"]);
    assert_same(
        "eperm-deref",
        &["--dereference", "-R", "-H", "root", "tree"],
    );
}

#[test]
fn nonroot_chgrp_same_group_succeeds() {
    let me = unsafe { libc::getgid() };
    let me_s = me.to_string();
    assert_same("samegid", &[&me_s, "tree/f1"]);
    assert_same("samegid-name", &["$(id -gn)", "tree/f1"]);
}

#[test]
fn group_operand_forms() {
    assert_same("grp-c", &["-c", "0", "tree/f1"]);
    assert_same("empty-spec", &["", "tree/f1"]);
    assert_same("noargs", &[]);
    assert_same("only-group", &["root"]);
    assert_same("badgroup", &["nosuchgroupxyz", "tree/f1"]);
    assert_same("overflow", &["99999999999999999999", "tree/f1"]);
    assert_same("colon-spec", &["root:root", "tree/f1"]);
}

#[test]
fn symlink_and_dangling_cases() {
    assert_same("dangle", &["root", "tree/dangle"]);
    assert_same("link-h", &["-h", "root", "tree/link"]);
    assert_same("link-v", &["-v", "root", "tree/link"]);
    assert_same("slinkdir", &["-R", "root", "tree/slinkdir"]);
    assert_same("missing", &["root", "nosuchfile"]);
    assert_same("missing-v", &["-v", "root", "nosuchfile"]);
}

#[test]
fn recursive_edge_cases() {
    assert_same("rec-dot", &["-R", "root", "."]);
    assert_same("rec-slashes", &["-Rv", "root", "tree//"]);
    assert_same("rec-dslash", &["-Rv", "root", "tree/sub/"]);
    assert_same("quiet", &["-f", "root", "tree/f1"]);
    assert_same("ref", &["--reference=tree/f1", "tree/sub/f2"]);
    assert_same("ref-missing", &["--reference=nosuch", "tree/f1"]);
    assert_same(
        "from-not-an-option",
        &["--from=root:root", "root", "tree/f1"],
    );
}

#[test]
fn non_utf8_operand() {
    let base = tmpdir("nonutf8");
    let g = base.join("g");
    let s = base.join("s");
    fs::create_dir_all(&g).unwrap();
    fs::create_dir_all(&s).unwrap();
    let name = std::ffi::OsStr::from_bytes(b"bad\xffname");
    fs::write(g.join(name), b"x").unwrap();
    fs::write(s.join(name), b"x").unwrap();
    let mut outs = Vec::new();
    for (dir, sig) in [(&g, false), (&s, true)] {
        let exe = if sig {
            env!("CARGO_BIN_EXE_chgrp")
        } else {
            "/usr/bin/chgrp"
        };
        let o = Command::new(exe)
            .arg("root")
            .arg(std::ffi::OsStr::from_bytes(b"bad\xffname"))
            .current_dir(dir)
            .output()
            .unwrap();
        outs.push((o.stdout, o.stderr, o.status.code().unwrap()));
    }
    // argv[0] differs (full path vs /usr/bin/chgrp) — compare suffixes.
    let strip = |b: &[u8]| {
        let s = String::from_utf8_lossy(b).into_owned();
        s.split_once(": ").map(|(_, r)| r.to_string()).unwrap_or(s)
    };
    assert_eq!(strip(&outs[0].1), strip(&outs[1].1));
    let _ = fs::remove_dir_all(&base);
}
