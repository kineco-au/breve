//! `breve serve` (story 103), run as the built binary with a stand-in
//! `breve-render` first on the PATH.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("breve-serve-e2e-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn request(port: u16, method: &str, path: &str, body: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    let status = reply[9..12].parse().unwrap();
    let body = reply.split_once("\r\n\r\n").unwrap().1.to_owned();
    (status, body)
}

#[cfg(unix)]
#[test]
fn a_score_is_served_saved_and_drawn() {
    use std::os::unix::fs::PermissionsExt;

    let dir = scratch("served");
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let fake = bin.join("breve-render");
    std::fs::write(
        &fake,
        "#!/bin/sh\ncase \"$6\" in\n  pdf) printf '%%PDF-1.7 engraved' > \"$2\" ;;\n  *) echo '<svg xmlns=\"http://www.w3.org/2000/svg\"><!-- drawn --></svg>' > \"$2\" ;;\nesac\necho \"$2\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let file = dir.join("score.breve");
    std::fs::copy(root().join("tests/fixtures/spec/section-19-1.breve"), &file).unwrap();

    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_breve"))
        .args(["serve", file.to_str().unwrap(), "--no-open"])
        .env("PATH", path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut url = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut url)
        .unwrap();
    let _running = Running(child);
    let port: u16 = url
        .trim()
        .trim_start_matches("http://127.0.0.1:")
        .trim_end_matches('/')
        .parse()
        .unwrap();

    let (status, page) = request(port, "GET", "/", "");
    assert_eq!(status, 200);
    assert!(page.contains("<textarea"));

    let (status, drawing) = request(port, "GET", "/drawing", "");
    assert_eq!(status, 200);
    assert!(drawing.contains("drawn"), "{drawing}");

    let edited = std::fs::read_to_string(&file)
        .unwrap()
        .replace("\"Example\"", "\"Edited\"");
    let (status, pdf) = request(port, "POST", "/pdf", &edited);
    assert_eq!(status, 200);
    assert_eq!(pdf, "%PDF-1.7 engraved");

    let (status, previewed) = request(port, "POST", "/preview", &edited);
    assert_eq!(status, 200);
    assert!(previewed.contains("drawn"), "{previewed}");
    assert!(
        !std::fs::read_to_string(&file)
            .unwrap()
            .contains("\"Edited\""),
        "a preview writes nothing"
    );
    let (status, _) = request(port, "POST", "/save", &edited);
    assert_eq!(status, 200);
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("\"Edited\"")
    );

    let (status, errors) = request(port, "POST", "/save", "breve 0.2\nbar 1\nVn: Q9\n");
    assert_eq!(status, 422, "{errors}");
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("\"Edited\"")
    );
}

#[test]
fn a_missing_file_is_refused() {
    let out = Command::new(env!("CARGO_BIN_EXE_breve"))
        .args(["serve", "no-such-score.breve", "--no-open"])
        .current_dir(root())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
