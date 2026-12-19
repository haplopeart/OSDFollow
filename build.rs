//! Stamps the binary with the commit it was built from.
//!
//! A person reporting that a log reads wrong needs to say which build they have, and
//! `CARGO_PKG_VERSION` alone cannot tell two builds of the same version apart. When there is no
//! git to ask - a source tarball, a packaged build - the answer is `unknown` rather than a guess.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs");

    let sha = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|sha| !sha.is_empty())
        .unwrap_or_else(|| "unknown".to_owned());

    println!("cargo:rustc-env=OSDFOLLOW_SHA={sha}");
    // The triple cargo is building for, so `--version` can say which of the shipped builds this is.
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_owned());
    println!("cargo:rustc-env=OSDFOLLOW_TARGET={target}");
}
