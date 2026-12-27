//! Integration tests for sigmaos-b2sum.

use std::io::Write;
use std::process::{Command, Stdio};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-b2sum"))
}

#[test]
fn stdin_empty_matches_known_vector() {
    let mut child = bin()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.starts_with("786a02f742015903c6c6fd852552d272912f4740e15847618a86e217f71f5419"));
    assert!(s.contains("  -"));
}

#[test]
fn file_hash_roundtrip_and_check() {
    let dir = std::env::temp_dir().join(format!("b2sum-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("data.bin");
    std::fs::write(&f, b"hello b2sum").unwrap();

    let out = bin().arg(&f).output().unwrap();
    assert!(out.status.success());
    let manifest = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(manifest.contains("  "));
    let hash = manifest.split_whitespace().next().unwrap();
    assert_eq!(hash.len(), 128);

    // Write manifest and verify with --check
    let mf = dir.join("sums.txt");
    std::fs::write(&mf, &manifest).unwrap();
    let out = bin()
        .args(["--check", mf.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "check failed: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("1 OK"));

    // Corrupt the file → check must fail
    std::fs::write(&f, b"tampered").unwrap();
    let out = bin()
        .args(["--check", mf.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("1 FAILED"));

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn missing_file_is_error_exit_1() {
    let out = bin().arg("/nonexistent/file").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("nonexistent"));
}

#[test]
fn unknown_option_is_error_exit_2() {
    let out = bin().arg("--bogus").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn multiple_files_all_hashed() {
    let dir = std::env::temp_dir().join(format!("b2sum-multi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f1 = dir.join("a");
    let f2 = dir.join("b");
    std::fs::write(&f1, b"aaa").unwrap();
    std::fs::write(&f2, b"bbb").unwrap();
    let out = bin()
        .args([f1.to_str().unwrap(), f2.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_ne!(lines[0], lines[1]); // different content → different hashes
    std::fs::remove_dir_all(&dir).ok();
}
