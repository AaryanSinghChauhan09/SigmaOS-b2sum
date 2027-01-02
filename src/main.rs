#![forbid(unsafe_code)]

//! sigmaos-b2sum — BLAKE2b checksum CLI (coreutils b2sum parity).

use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use sigmaos_b2sum_lib as b2;

fn usage() -> &'static str {
    "sigmaos-b2sum — compute or check BLAKE2b-512 checksums\n\
     \n\
     USAGE:\n  \
       sigmaos-b2sum [OPTION]... [FILE]...\n  \
       sigmaos-b2sum --check [FILE]...\n\
     \n\
     With no FILE, or when FILE is -, read standard input.\n\
     \n\
     OPTIONS:\n  \
       -b, --binary    read in binary mode (default; marker '*')\n  \
           --tag      create a BSD-style checksum (not yet supported)\n  \
       -c, --check     read sums from the FILEs and check them\n  \
       -h, --help      display this help and exit\n\
     Output format matches b2sum(1): \"<128-hex>  <name>\".\n"
}

fn run() -> Result<ExitCode, String> {
    let mut check = false;
    let mut files: Vec<String> = Vec::new();
    let mut saw_stdin = false;

    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{}", usage());
                return Ok(ExitCode::SUCCESS);
            }
            "-c" | "--check" => check = true,
            "-b" | "--binary" => {} // default mode
            "--tag" => return Err("--tag is not supported yet".into()),
            other if other.starts_with('-') && other != "-" => {
                return Err(format!("unknown option: {other}"));
            }
            other => {
                if other == "-" {
                    saw_stdin = true;
                }
                files.push(other.to_string());
            }
        }
    }

    if check {
        // Read checksum manifests from files (or stdin).
        let mut all_ok = true;
        let mut any = false;
        if files.is_empty() {
            saw_stdin = true;
        }
        let mut texts = Vec::new();
        if saw_stdin || files.is_empty() {
            let mut s = String::new();
            std::io::stdin()
                .read_to_string(&mut s)
                .map_err(|e| e.to_string())?;
            texts.push(s);
        }
        for f in &files {
            if f == "-" {
                continue; // stdin already handled
            }
            texts.push(std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?);
        }
        for t in &texts {
            let rep = b2::check_lines(t);
            any = true;
            println!(
                "sigmaos-b2sum: {} OK, {} FAILED, {} could not be read",
                rep.ok, rep.failed, rep.unreadable
            );
            if rep.failed > 0 || rep.unreadable > 0 {
                all_ok = false;
            }
        }
        if !any {
            println!("sigmaos-b2sum: no properly formatted checksum lines found");
            return Ok(ExitCode::from(1));
        }
        return Ok(if all_ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        });
    }

    // Hash mode — process args in order; "-" hashes stdin at that point.
    let mut had_error = false;
    if files.is_empty() {
        files.push("-".to_string());
    }
    for f in &files {
        if f == "-" {
            match b2::hash_stdin() {
                Ok(h) => {
                    let _ = b2::print_hash(&h, "-");
                }
                Err(e) => {
                    eprintln!("sigmaos-b2sum: -: {e}");
                    had_error = true;
                }
            }
            continue;
        }
        match b2::hash_file(Path::new(f)) {
            Ok(h) => {
                let _ = b2::print_hash(&h, f);
            }
            Err(e) => {
                eprintln!("sigmaos-b2sum: {f}: {e}");
                had_error = true;
            }
        }
    }
    Ok(if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("sigmaos-b2sum: {e}");
            ExitCode::from(2)
        }
    }
}
