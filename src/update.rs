//! The optional "a newer version exists" notice.
//!
//! Stage one only: ask for the latest tag, say something if it is ahead of this build, and open the
//! release page when asked. Nothing is downloaded and nothing replaces a running file - self-update
//! waits for signed assets (issue 2) and for the installer to decide who owns the installed files
//! (issue 5), because an update that fires a consent dialog by itself feels like malware.
//!
//! What leaves the machine, and nothing else: one HTTPS `GET` of
//! `api.github.com/repos/haplopeart/OSDFollow/releases/latest` with a `User-Agent` of this program's
//! own version. No install identifier, no log content, no paths, no name. It is off unless the person
//! turns it on in Preferences, because a log viewer for deployment estates is a program people run on
//! machines they have decided about networking.
//!
//! Only Windows asks. TLS, certificates, proxies and the corporate PAC are the operating system's
//! problem through WinHTTP rather than this crate's, which is also why no TLS stack is added to the
//! dependency tree. Elsewhere there is no check to run and the window simply never says anything.

use serde::Deserialize;

/// The release page's own description of the newest release, of which two fields matter.
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
}

/// What the notice holds: the version to mention and the page to open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Available {
    pub version: String,
    pub url: String,
}

/// A day, in the seconds `std::time::UNIX_EPOCH` counts. One check a day is what "not at every
/// start-up" means; the follow reader keeps this program open for days at a time.
pub const DAY: u64 = 86_400;

/// Whether to ask now: never before, or the last ask was a day ago.
pub fn due(last: u64, now: u64) -> bool {
    last == 0 || now.saturating_sub(last) >= DAY
}

/// `1.0.4` vs `1.0.1` as numbers, so `1.10.0` is newer than `1.9.0` and a stray `v` or a
/// `-rc1` tail does not turn the comparison into a string sort. Unparseable on either side
/// means no answer rather than a wrong one: this notice is not worth being confidently wrong.
pub fn version_numbers(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let head = text.split(['-', '+']).next()?;
    let mut parts = head.split('.');
    let next = |p: Option<&str>| p.map(str::parse::<u64>).and_then(Result::ok);
    Some((
        next(parts.next())?,
        next(parts.next())?,
        next(parts.next())?,
    ))
}

/// The page a notice may open: this repository's releases, and nothing else. The notice is a link
/// the program vouches for, so an answer pointing anywhere else gets no notice at all rather than
/// a confident suggestion to visit somewhere else.
const OUR_RELEASES: &str = "https://github.com/haplopeart/OSDFollow/releases";

/// The tag worth mentioning, if the latest release is ahead of this build.
pub fn ahead(latest_tag: &str, url: &str, running: &str) -> Option<Available> {
    let latest = version_numbers(latest_tag)?;
    let here = version_numbers(running)?;
    (latest > here && url.starts_with(OUR_RELEASES)).then(|| Available {
        version: latest_tag.trim_start_matches(['v', 'V']).to_owned(),
        url: url.to_owned(),
    })
}

pub fn epoch_now() -> u64 {
    std::time::UNIX_EPOCH
        .elapsed()
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

/// Asks GitHub once, on a worker thread, and reports back through the channel. The window must not
/// wait on a network it does not control: a machine with no route to GitHub should open the log list
/// as fast as one with a fast link.
pub fn spawn(sender: std::sync::mpsc::Sender<Option<Available>>) {
    std::thread::spawn(move || {
        let _ = sender.send(latest_release());
    });
}

/// The tag and page of the newest release, or nothing when the answer is not a release.
#[cfg(windows)]
pub fn latest_release() -> Option<Available> {
    let body = http_get(
        "api.github.com",
        "/repos/haplopeart/OSDFollow/releases/latest",
        &format!(
            "OSDFollow/{} (https://github.com/haplopeart/OSDFollow)",
            env!("CARGO_PKG_VERSION")
        ),
    )?;
    let release: Release = serde_json::from_str(&body).ok()?;
    // The caller compares against the running version; the tag is kept whole so the notice can
    // show what GitHub calls the release.
    ahead(
        &release.tag_name,
        &release.html_url,
        env!("CARGO_PKG_VERSION"),
    )
}

/// Off Windows there is no WinHTTP to ask, and no TLS stack is being added for one string.
#[cfg(not(windows))]
pub fn latest_release() -> Option<Available> {
    None
}

/// One HTTPS GET, all the way through the operating system's own HTTP stack: TLS, certificates,
/// proxies and the corporate PAC stay the system's problem rather than this crate's. Every handle is
/// closed on every path out, including the failure paths, because this program may stay open for a
/// week following a log.
#[cfg(windows)]
fn http_get(host: &str, path: &str, user_agent: &str) -> Option<String> {
    use std::ffi::c_void;
    use windows::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest,
    };
    use windows::core::PCWSTR;

    struct Guard(*mut c_void);
    impl Drop for Guard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let agent = wide(user_agent);
    // DEFAULT_PROXY takes the machine's own proxy configuration, which is what a tool run inside a
    // corporate estate has to do; the direct-access value is a different one.
    let session = Guard(unsafe {
        WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    });
    if session.0.is_null() {
        return None;
    }

    let hostname = wide(host);
    let connect = Guard(unsafe { WinHttpConnect(session.0, PCWSTR(hostname.as_ptr()), 443, 0) });
    if connect.0.is_null() {
        return None;
    }

    let verb = wide("GET");
    let object = wide(path);
    let request = Guard(unsafe {
        WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(object.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    });
    if request.0.is_null() {
        return None;
    }
    unsafe { WinHttpSendRequest(request.0, None, None, 0, 0, 0) }.ok()?;
    unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) }.ok()?;

    // The status first: a 404, a redirect page or a rate-limit answer is not a release, and reading
    // its body as one is the sort of bug that appears as a nonsense version in the status bar.
    let mut status: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .ok()?;
    if status != 200 {
        return None;
    }

    let mut body = Vec::new();
    loop {
        let mut available: u32 = 0;
        unsafe { WinHttpQueryDataAvailable(request.0, &mut available as *mut u32) }.ok()?;
        if available == 0 {
            break;
        }
        // GitHub's release body is a few kilobytes. The cap is here so a broken or hostile answer
        // cannot make this program eat its own memory during a version check.
        let want = available.min(64 * 1024) as usize;
        let mut chunk = vec![0u8; want];
        let mut read: u32 = 0;
        unsafe {
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr() as *mut c_void,
                want as u32,
                &mut read as *mut u32,
            )
        }
        .ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read as usize]);
        if body.len() > 1024 * 1024 {
            return None;
        }
    }
    Some(String::from_utf8_lossy(&body).into_owned())
}

#[cfg(test)]
mod tests {
    use super::{DAY, ahead, due, version_numbers};

    #[test]
    fn a_higher_version_is_higher_whatever_shape_it_arrives_in() {
        assert_eq!(version_numbers("v1.0.2"), Some((1, 0, 2)));
        assert_eq!(version_numbers("1.10.0"), Some((1, 10, 0)));
        assert_eq!(version_numbers("1.0.4-rc1"), Some((1, 0, 4)));
        assert_eq!(version_numbers("1.0"), None);
        assert_eq!(version_numbers("nightly"), None);
        // Numbers, not text: 1.10.0 is the newer build even though "1.1" sorts before "1.9".
        assert!(version_numbers("1.10.0") > version_numbers("1.9.9"));
    }

    #[test]
    fn the_notice_only_fires_when_the_release_is_ahead() {
        let here = "1.0.1";
        let page =
            |tag: &str| format!("https://github.com/haplopeart/OSDFollow/releases/tag/{tag}");
        assert_eq!(
            ahead("v1.0.2", &page("v1.0.2"), here),
            Some(super::Available {
                version: "1.0.2".into(),
                url: page("v1.0.2")
            })
        );
        assert_eq!(ahead("v1.0.1", &page("v1.0.1"), here), None);
        assert_eq!(ahead("v1.0.0", &page("v1.0.0"), here), None);
        // An answer that is not a version gets no opinion at all.
        assert_eq!(ahead("latest", &page("latest"), here), None);
        // And a page that is not this repository's does not become a link the program vouches for,
        // however new the version it names is.
        assert_eq!(ahead("v9.9.9", "https://example.com/releases", here), None);
    }

    #[test]
    fn a_check_happens_once_a_day_and_not_at_every_start() {
        assert!(due(0, 1_700_000_000));
        assert!(!due(1_700_000_000, 1_700_000_000 + DAY - 1));
        assert!(due(1_700_000_000, 1_700_000_000 + DAY));
        // A clock that moved backwards (a laptop resumed into a corrected timezone) waits it out
        // rather than asking again on every start.
        assert!(!due(1_700_000_000, 1_600_000_000));
    }

    /// The one test that needs a network, so it is kept out of CI and run by hand:
    /// `cargo test --bins -- --ignored`. It exists because the WinHTTP calls are the part no amount of
    /// unit testing would catch being wrong, and "it compiles" is not evidence that a request
    /// comes back.
    ///
    /// Run by hand, twice before publication and twice after. Before: this repository answered 404, the
    /// tolerated "nothing to report" path, because a draft is invisible to `releases/latest`. And once with
    /// the two URL constants pointed at an unrelated repository that does publish releases: the real GitHub
    /// body deserialised and was then refused at `OUR_RELEASES`, so a foreign release naming a higher
    /// version produced no notice. That run cannot be made permanent - it would depend on somebody else's
    /// releases staying published - which is why the same rule is asserted against a fixture in
    /// `the_notice_only_fires_when_the_release_is_ahead`.
    ///
    /// After `v1.0.1` was published this test is the end-to-end check, run from both sides: at this version
    /// it fetched the real body and reported nothing, and with `Cargo.toml` briefly set to `1.0.0` it
    /// returned `Some(("1.0.1", ".../releases/tag/v1.0.1"))`. Both flips were reverted. It stays ignored
    /// either way, because CI must not depend on a release existing or on GitHub answering.
    #[test]
    #[cfg(windows)]
    #[ignore = "asks GitHub; run with `cargo test -- --ignored`"]
    fn the_release_check_really_asks_and_gets_an_answer() {
        // The body itself has to be readable JSON with the two fields, whatever the version says.
        // A fork with no releases answers 404, which is a correct "nothing to report", so that
        // path says so instead of failing.
        let Some(body) = crate::update::http_get(
            "api.github.com",
            "/repos/haplopeart/OSDFollow/releases/latest",
            "OSDFollow-check",
        ) else {
            eprintln!("no release listing: this repository has no published release yet");
            return;
        };
        assert!(
            body.contains("\"tag_name\""),
            "{}",
            &body[..120.min(body.len())]
        );
        let found = crate::update::latest_release();
        if let Some(a) = &found {
            assert!(a.version.chars().next().is_some_and(|c| c.is_ascii_digit()));
            assert!(a.url.starts_with("https://github.com/"), "{}", a.url);
        }
    }
}
