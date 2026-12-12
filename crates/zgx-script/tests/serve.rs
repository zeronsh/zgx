//! `zgx serve`: a site served on this machine, its HTML marked so a page
//! knows to subscribe, the app's files read by their paths, and each save
//! in the app's folder told to the page as a server-sent event.
#![cfg(any(target_os = "macos", windows, target_os = "linux"))]
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    path::{Path, PathBuf},
    time::Duration,
};
use zgx_script::serve::{MARK, Options, Server, start};

/// A fresh folder for a test, with a site and an app beside it.
fn folders(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("zgx-serve-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (site, app) = (dir.join("site"), dir.join("app"));
    std::fs::create_dir_all(&site).unwrap();
    std::fs::create_dir_all(app.join("video")).unwrap();
    std::fs::write(site.join("index.html"), "<!doctype html>\n<p>hi</p>\n").unwrap();
    std::fs::write(site.join("app.js"), "export {};\n").unwrap();
    std::fs::write(app.join("video/video.luau"), "return 1\n").unwrap();
    std::fs::write(app.join("main.odin"), "package main\n").unwrap();
    std::fs::write(app.join(".notes"), "mine\n").unwrap();
    (site, app)
}

fn served(site: &Path, app: Option<&Path>) -> Server {
    start(Options {
        site: site.to_owned(),
        app: app.map(Path::to_owned),
        address: "127.0.0.1:0".parse().unwrap(),
    })
    .unwrap()
}

/// A GET's status and body.
fn get(at: SocketAddr, path: &str) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(at).unwrap();
    write!(stream, "GET {path} HTTP/1.1\r\nHost: here\r\n\r\n").unwrap();
    let mut all = Vec::new();
    stream.read_to_end(&mut all).unwrap();
    let split = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let status = std::str::from_utf8(&all[9..12]).unwrap().parse().unwrap();
    (status, all[split + 4..].to_vec())
}

#[test]
fn a_site_is_served_marked_with_its_apps_files() {
    let (site, app) = folders("site");
    let server = served(&site, Some(&app));
    assert_eq!(server.address().ip().to_string(), "127.0.0.1");
    let (status, page) = get(server.address(), "/");
    assert_eq!(status, 200);
    let page = String::from_utf8(page).unwrap();
    assert_eq!(
        page,
        format!("<!doctype html>\n{MARK}\n<p>hi</p>\n"),
        "the mark after the doctype"
    );
    assert_eq!(
        get(server.address(), "/app.js?v=1"),
        (200, b"export {};\n".to_vec())
    );
    let file = get(server.address(), "/__zgx/files/video/video.luau");
    assert_eq!(file, (200, b"return 1\n".to_vec()));
    // What build.sh leaves out of a page, and what isn't under the folders.
    for path in [
        "/__zgx/files/main.odin",
        "/__zgx/files/.notes",
        "/__zgx/files/../site/app.js",
        "/../app/video/video.luau",
        "/%2e%2e/app/video/video.luau",
        "/nothing.js",
    ] {
        assert_eq!(get(server.address(), path).0, 404, "{path}");
    }
}

#[test]
fn nothing_outside_the_site_and_the_app_is_served() {
    let (site, app) = folders("outside");
    let secret = site.parent().unwrap().join("secret.txt");
    std::fs::write(&secret, "not the page's\n").unwrap();
    let server = served(&site, Some(&app));
    let at = server.address();
    let secret_path = secret.canonicalize().unwrap();
    let absolute = secret_path.to_string_lossy().replace('\\', "/");
    for path in [
        "/../secret.txt".to_owned(),
        "/%2e%2e/secret.txt".to_owned(),
        "/%2E%2E%2Fsecret.txt".to_owned(),
        "/..%5Csecret.txt".to_owned(),
        "/__zgx/files/../secret.txt".to_owned(),
        "/__zgx/files/%2e%2e/secret.txt".to_owned(),
        format!("/{absolute}"),
        format!("//{absolute}"),
        format!("/__zgx/files/{absolute}"),
    ] {
        let (status, body) = get(at, &path);
        assert_eq!(status, 404, "{path}: {}", String::from_utf8_lossy(&body));
    }
}

/// Links out of the folders served aren't followed out of them, nor
/// watched; one within them is served.
#[cfg(unix)]
#[test]
fn links_out_of_the_folders_lead_nowhere() {
    use std::os::unix::fs::symlink;
    let (site, app) = folders("links");
    let outside = site.parent().unwrap().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("secret.txt"), "not the page's\n").unwrap();
    symlink(outside.join("secret.txt"), site.join("secret.txt")).unwrap();
    symlink(&outside, site.join("out")).unwrap();
    symlink(outside.join("secret.txt"), app.join("secret.luau")).unwrap();
    symlink(&outside, app.join("out")).unwrap();
    symlink(site.join("app.js"), site.join("within.js")).unwrap();
    std::fs::create_dir(outside.join("page")).unwrap();
    symlink(outside.join("secret.txt"), outside.join("page/index.html")).unwrap();
    symlink(outside.join("page"), site.join("page")).unwrap();
    let server = served(&site, Some(&app));
    let at = server.address();
    for path in [
        "/secret.txt",
        "/out/secret.txt",
        "/page/",
        "/__zgx/files/secret.luau",
        "/__zgx/files/out/secret.txt",
    ] {
        assert_eq!(get(at, path).0, 404, "{path}");
    }
    assert_eq!(get(at, "/within.js"), (200, b"export {};\n".to_vec()));
    // Saved outside, through a link: nothing is told.
    let mut events = Events::open(at);
    std::fs::write(outside.join("secret.txt"), "changed\n").unwrap();
    std::fs::write(app.join("video/video.luau"), "return 3\n").unwrap();
    let said = events.next();
    assert_eq!(said["changed"], serde_json::json!(["video/video.luau"]));
}

#[test]
fn listening_beyond_this_machine_is_warned_of() {
    assert_eq!(
        zgx_script::serve::exposed("127.0.0.1:8000".parse().unwrap()),
        None
    );
    assert_eq!(
        zgx_script::serve::exposed("[::1]:8000".parse().unwrap()),
        None
    );
    for address in ["0.0.0.0:8000", "192.168.1.20:8000", "[::]:8000"] {
        let warning = zgx_script::serve::exposed(address.parse().unwrap()).expect(address);
        assert!(warning.contains("readable from the network"), "{warning}");
    }
}

#[test]
fn a_site_without_an_app_is_served_as_it_is() {
    let (site, _) = folders("alone");
    let server = served(&site, None);
    assert!(server.app().is_none());
    let (_, page) = get(server.address(), "/index.html");
    assert_eq!(
        page, b"<!doctype html>\n<p>hi</p>\n",
        "no mark: the page doesn't subscribe"
    );
    assert_eq!(get(server.address(), "/__zgx/changes").0, 404);
}

#[test]
fn a_site_built_from_an_app_follows_that_app() {
    let (site, app) = folders("built");
    let root = app.canonicalize().unwrap();
    let files = format!(
        "export const root = \"{}\";\nexport const files = {{}};\n",
        root.display()
    );
    std::fs::write(site.join("files.js"), files).unwrap();
    assert_eq!(served(&site, None).app(), Some(root.as_path()));
}

/// The events said on a page's subscription, as they come.
struct Events(BufReader<TcpStream>);
impl Events {
    fn open(at: SocketAddr) -> Self {
        let mut stream = TcpStream::connect(at).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        write!(stream, "GET /__zgx/changes HTTP/1.1\r\nHost: here\r\n\r\n").unwrap();
        let mut events = Self(BufReader::new(stream));
        // Subscribed once its first comment comes.
        let mut line = String::new();
        while !line.starts_with(": following") {
            line.clear();
            events.0.read_line(&mut line).unwrap();
        }
        events
    }
    /// The next event's data, as JSON.
    fn next(&mut self) -> serde_json::Value {
        let mut line = String::new();
        loop {
            line.clear();
            assert!(self.0.read_line(&mut line).unwrap() > 0, "the stream ended");
            if let Some(data) = line.strip_prefix("data: ") {
                return serde_json::from_str(data).unwrap();
            }
        }
    }
}

#[test]
fn each_save_is_told_to_the_page() {
    let (site, app) = folders("saves");
    let server = served(&site, Some(&app));
    let mut events = Events::open(server.address());
    let root = app.canonicalize().unwrap().to_string_lossy().into_owned();
    // As the page is told it: without Windows' `\\?\`.
    let root = root.strip_prefix(r"\\?\").unwrap_or(&root);

    std::fs::write(app.join("video/video.luau"), "return 2\n").unwrap();
    let said = events.next();
    assert_eq!(said["root"], root);
    assert_eq!(said["changed"], serde_json::json!(["video/video.luau"]));
    assert_eq!(said["removed"], serde_json::json!([]));
    assert_eq!(
        get(server.address(), "/__zgx/files/video/video.luau").1,
        b"return 2\n"
    );

    // A file in a new folder, and one saved as editors do: written beside
    // it and renamed over it.
    std::fs::create_dir(app.join("locales")).unwrap();
    std::fs::write(app.join("locales/en.json"), "{}").unwrap();
    std::fs::write(app.join("video/.video.luau.swp"), "return 3\n").unwrap();
    std::fs::rename(
        app.join("video/.video.luau.swp"),
        app.join("video/video.luau"),
    )
    .unwrap();
    let mut changed = std::collections::BTreeSet::new();
    while changed.len() < 2 {
        let said = events.next();
        for name in said["changed"].as_array().unwrap() {
            changed.insert(name.as_str().unwrap().to_owned());
        }
    }
    assert_eq!(
        Vec::from_iter(changed),
        ["locales/en.json", "video/video.luau"]
    );

    // Odin's sources and hidden files aren't the page's.
    std::fs::write(app.join("main.odin"), "package main // saved\n").unwrap();
    std::fs::remove_file(app.join("locales/en.json")).unwrap();
    let said = events.next();
    assert_eq!(said["changed"], serde_json::json!([]));
    assert_eq!(said["removed"], serde_json::json!(["locales/en.json"]));
}
