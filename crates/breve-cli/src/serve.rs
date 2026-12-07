//! `breve serve`: one score edited in the browser, with its drawing beside
//! it, following the markup as it is typed, and exported as PDF (stories
//! 103, 105, 107).

use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tiny_http::{Header, Response, Server};

const PAGE: &str = include_str!("serve.html");
const MAX_BODY: u64 = 16 * 1024 * 1024;

/// Draws Breve markup as SVG pages, or says why it could not.
pub type Render = dyn Fn(&str) -> Result<Vec<String>, String>;

/// Engraves Breve markup as one PDF, or says why it could not.
pub type Pdf = dyn Fn(&str) -> Result<Vec<u8>, String>;

pub struct State<'a> {
    pub file: PathBuf,
    /// The `Host` values answered: `127.0.0.1:PORT`, `localhost:PORT`, and the
    /// listening address's when it is another.
    pub hosts: Vec<String>,
    pub render: &'a Render,
    pub pdf: &'a Pdf,
}

/// The `Host` values a server listening on ADDRESS:PORT answers.
pub fn hosts(address: IpAddr, port: u16) -> Vec<String> {
    let mut hosts = vec![format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let own = SocketAddr::new(address, port).to_string();
    if !address.is_unspecified() && !hosts.contains(&own) {
        hosts.push(own);
    }
    hosts
}

/// The URL to print: the listening address, or the loopback one when it
/// listens on every address.
pub fn url(address: IpAddr, port: u16) -> String {
    if address.is_unspecified() {
        format!("http://127.0.0.1:{port}/")
    } else {
        format!("http://{}/", SocketAddr::new(address, port))
    }
}

pub struct Request<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub host: Option<&'a str>,
    pub origin: Option<&'a str>,
    pub body: &'a str,
}

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

fn json(status: u16, value: serde_json::Value) -> Reply {
    Reply {
        status,
        content_type: "application/json",
        body: value.to_string().into_bytes(),
    }
}

fn refused(status: u16, message: &str) -> Reply {
    json(status, serde_json::json!({ "error": message }))
}

fn drawing(state: &State, text: &str) -> serde_json::Value {
    match (state.render)(text) {
        Ok(pages) => serde_json::json!({ "pages": pages }),
        Err(e) => serde_json::json!({ "pages": [], "error": e }),
    }
}

/// Answers one request. Only the address the server printed is answered, and
/// a save from another site is refused, so no web page can reach it.
pub fn handle(state: &State, req: &Request) -> Reply {
    let ours = &state.hosts;
    if !req.host.is_some_and(|h| ours.iter().any(|o| o == h)) {
        return refused(403, "unknown host");
    }
    if let Some(origin) = req.origin
        && !ours.iter().any(|o| origin == format!("http://{o}"))
    {
        return refused(403, "another site's request");
    }
    let path = req.path.split('?').next().unwrap_or_default();
    match (req.method, path) {
        ("GET", "/") => Reply {
            status: 200,
            content_type: "text/html; charset=utf-8",
            body: PAGE.as_bytes().to_vec(),
        },
        ("GET", "/score") => match std::fs::read_to_string(&state.file) {
            Ok(text) => json(
                200,
                serde_json::json!({ "file": state.file.display().to_string(), "text": text }),
            ),
            Err(e) => refused(500, &format!("{}: {e}", state.file.display())),
        },
        ("GET", "/drawing") => match std::fs::read_to_string(&state.file) {
            Ok(text) => json(200, drawing(state, &text)),
            Err(e) => refused(500, &format!("{}: {e}", state.file.display())),
        },
        ("POST", "/preview") => preview(state, req.body),
        ("POST", "/save") => save(state, req.body),
        ("POST", "/pdf") => pdf(state, req.body),
        (_, "/" | "/score" | "/drawing" | "/preview" | "/save" | "/pdf") => {
            refused(405, "method not allowed")
        }
        _ => refused(404, "not found"),
    }
}

/// The markup's errors, as `breve check --json` lists them, or 422 with them.
fn errors(text: &str) -> Result<(), Reply> {
    let errors = if text.trim().is_empty() {
        vec![serde_json::json!({ "line": 1, "column": 1, "message": "empty, no score" })]
    } else {
        match breve::parse(text) {
            Ok(_) => return Ok(()),
            Err(errors) => errors.iter().map(crate::error_json).collect(),
        }
    };
    Err(json(422, serde_json::json!({ "errors": errors })))
}

/// Draws the markup sent, without writing the file.
fn preview(state: &State, text: &str) -> Reply {
    if let Err(reply) = errors(text) {
        return reply;
    }
    json(200, drawing(state, text))
}

/// Engraves the markup sent as a PDF, without writing the file.
fn pdf(state: &State, text: &str) -> Reply {
    if let Err(reply) = errors(text) {
        return reply;
    }
    match (state.pdf)(text) {
        Ok(bytes) => Reply {
            status: 200,
            content_type: "application/pdf",
            body: bytes,
        },
        Err(e) => refused(500, &e),
    }
}

fn save(state: &State, text: &str) -> Reply {
    if let Err(reply) = errors(text) {
        return reply;
    }
    if let Err(e) = std::fs::write(&state.file, text) {
        return refused(500, &format!("{}: {e}", state.file.display()));
    }
    json(200, drawing(state, text))
}

/// Draws with `breve-render` from the `PATH`: one SVG per page.
pub fn render_with_breve_render(text: &str) -> Result<Vec<String>, String> {
    breve_render(text, "svg").map(|pages| {
        pages
            .into_iter()
            .map(|p| String::from_utf8_lossy(&p).into_owned())
            .collect()
    })
}

/// Engraves with `breve-render` from the `PATH`: one PDF.
pub fn pdf_with_breve_render(text: &str) -> Result<Vec<u8>, String> {
    breve_render(text, "pdf")?
        .into_iter()
        .next()
        .ok_or_else(|| "breve-render wrote no PDF".to_owned())
}

/// Runs `breve-render --to TO` on the markup in a scratch folder, and reads
/// the files it lists.
fn breve_render(text: &str, to: &str) -> Result<Vec<Vec<u8>>, String> {
    static RUN: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "breve-serve-{}-{}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join("score.breve");
    if let Err(e) = std::fs::write(&file, text) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(format!("{}: {e}", file.display()));
    }
    let result = Command::new("breve-render")
        .arg(&file)
        .arg(dir.join(format!("score.{to}")))
        .args(["--from", "breve", "--to", to])
        .output();
    let pages = match result {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err("drawing needs breve-render on the PATH; see the README's Install".to_owned())
        }
        Err(e) => Err(format!("breve-render: {e}")),
        Ok(out) if !out.status.success() => {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
        }
        Ok(out) => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| std::fs::read(l).map_err(|e| format!("{l}: {e}")))
            .collect(),
    };
    let _ = std::fs::remove_dir_all(&dir);
    pages
}

fn open_browser(url: &str) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = Command::new(opener)
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

fn header<'a>(rq: &'a tiny_http::Request, name: &'static str) -> Option<&'a str> {
    rq.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str())
}

/// Serves FILE until stopped, and gives the exit code.
pub fn serve(file: &str, address: IpAddr, port: u16, open: bool) -> u8 {
    if let Err(e) = std::fs::read_to_string(file) {
        eprintln!("breve: {file}: {e}");
        return crate::USAGE;
    }
    let server = match Server::http(SocketAddr::new(address, port)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "breve: cannot listen on {}: {e}",
                SocketAddr::new(address, port)
            );
            return crate::USAGE;
        }
    };
    let port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .unwrap_or(port);
    let url = url(address, port);
    println!("{url}");
    eprintln!("breve: editing {file}; Ctrl-C stops");
    if open {
        open_browser(&url);
    }
    let state = State {
        file: PathBuf::from(file),
        hosts: hosts(address, port),
        render: &render_with_breve_render,
        pdf: &pdf_with_breve_render,
    };
    for mut rq in server.incoming_requests() {
        let mut body = String::new();
        let reply = if rq
            .as_reader()
            .take(MAX_BODY)
            .read_to_string(&mut body)
            .is_err()
        {
            refused(400, "the body is not UTF-8 text")
        } else {
            let method = rq.method().as_str().to_owned();
            handle(
                &state,
                &Request {
                    method: &method,
                    path: rq.url(),
                    host: header(&rq, "Host"),
                    origin: header(&rq, "Origin"),
                    body: &body,
                },
            )
        };
        let response = Response::from_data(reply.body)
            .with_status_code(reply.status)
            .with_header(Header::from_bytes("Content-Type", reply.content_type).unwrap())
            .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap());
        let _ = rq.respond(response);
    }
    crate::VALID
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = include_str!("../../../tests/fixtures/spec/section-19-1.breve");

    fn scratch(text: &str) -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "breve-serve-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("score.breve");
        std::fs::write(&file, text).unwrap();
        file
    }

    fn engraved(text: &str) -> Result<Vec<u8>, String> {
        Ok(format!("%PDF-1.7 {}", text.lines().nth(1).unwrap_or_default()).into_bytes())
    }

    fn drawn(_: &str) -> Result<Vec<String>, String> {
        Ok(vec!["<svg>1</svg>".into(), "<svg>2</svg>".into()])
    }

    fn ask(state: &State, method: &str, path: &str, origin: Option<&str>, body: &str) -> Reply {
        handle(
            state,
            &Request {
                method,
                path,
                host: Some("127.0.0.1:4000"),
                origin,
                body,
            },
        )
    }

    fn state(file: PathBuf) -> State<'static> {
        State {
            file,
            hosts: hosts("127.0.0.1".parse().unwrap(), 4000),
            render: &drawn,
            pdf: &engraved,
        }
    }

    fn body(reply: &Reply) -> serde_json::Value {
        serde_json::from_slice(&reply.body).unwrap()
    }

    #[test]
    fn the_page_is_one_self_contained_file() {
        let s = state(scratch(GOOD));
        let reply = ask(&s, "GET", "/", None, "");
        assert_eq!(reply.status, 200);
        assert!(reply.content_type.starts_with("text/html"));
        let page = String::from_utf8(reply.body).unwrap();
        assert!(!page.contains("src=\"http") && !page.contains("href=\"http"));
        assert!(page.contains("id=\"export\""));
    }

    #[test]
    fn the_score_and_its_drawing_are_served() {
        let s = state(scratch(GOOD));
        let score = body(&ask(&s, "GET", "/score", None, ""));
        assert_eq!(score["text"], GOOD);
        let drawing = body(&ask(&s, "GET", "/drawing", None, ""));
        assert_eq!(drawing["pages"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_save_that_checks_is_written_and_drawn() {
        let file = scratch("");
        let s = state(file.clone());
        let reply = ask(&s, "POST", "/save", Some("http://127.0.0.1:4000"), GOOD);
        assert_eq!(reply.status, 200);
        assert_eq!(body(&reply)["pages"][0], "<svg>1</svg>");
        assert_eq!(std::fs::read_to_string(file).unwrap(), GOOD);
    }

    #[test]
    fn a_save_that_does_not_check_writes_nothing() {
        let file = scratch(GOOD);
        let s = state(file.clone());
        let bad = GOOD.replacen("Vn:", "Vn: Q#9/0 ", 1);
        let reply = ask(&s, "POST", "/save", None, &bad);
        assert_eq!(
            reply.status,
            422,
            "{}",
            String::from_utf8_lossy(&reply.body)
        );
        let errors = body(&reply)["errors"].as_array().unwrap().clone();
        assert!(!errors.is_empty());
        assert!(errors[0]["line"].as_u64().unwrap() > 0);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), GOOD);
        assert_eq!(ask(&s, "POST", "/save", None, "  \n").status, 422);
    }

    #[test]
    fn a_preview_draws_without_writing() {
        fn echoed(text: &str) -> Result<Vec<String>, String> {
            Ok(vec![text.lines().nth(1).unwrap_or_default().to_owned()])
        }
        let file = scratch(GOOD);
        let s = State {
            file: file.clone(),
            hosts: hosts("127.0.0.1".parse().unwrap(), 4000),
            render: &echoed,
            pdf: &engraved,
        };
        let edited = GOOD.replace("\"Example\"", "\"Preview\"");
        let reply = ask(
            &s,
            "POST",
            "/preview",
            Some("http://127.0.0.1:4000"),
            &edited,
        );
        assert_eq!(reply.status, 200);
        assert_eq!(body(&reply)["pages"][0], "title \"Preview\"");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), GOOD);

        let bad = ask(&s, "POST", "/preview", None, "breve 0.4\nbar 1\nVn: Q9\n");
        assert_eq!(bad.status, 422);
        assert!(!body(&bad)["errors"].as_array().unwrap().is_empty());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), GOOD);
        assert_eq!(ask(&s, "GET", "/preview", None, "").status, 405);
        assert_eq!(
            ask(&s, "POST", "/preview", Some("https://evil.example"), GOOD).status,
            403
        );
    }

    #[test]
    fn the_markup_is_exported_as_pdf_without_writing() {
        let file = scratch(GOOD);
        let s = state(file.clone());
        let edited = GOOD.replace("\"Example\"", "\"Exported\"");
        let reply = ask(&s, "POST", "/pdf", Some("http://127.0.0.1:4000"), &edited);
        assert_eq!(reply.status, 200);
        assert_eq!(reply.content_type, "application/pdf");
        assert_eq!(reply.body, b"%PDF-1.7 title \"Exported\"");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), GOOD);

        let bad = ask(&s, "POST", "/pdf", None, "breve 0.4\nbar 1\nVn: Q9\n");
        assert_eq!(bad.status, 422);
        assert!(!body(&bad)["errors"].as_array().unwrap().is_empty());
        assert_eq!(ask(&s, "GET", "/pdf", None, "").status, 405);
        assert_eq!(
            ask(&s, "POST", "/pdf", Some("https://evil.example"), GOOD).status,
            403
        );

        fn failed(_: &str) -> Result<Vec<u8>, String> {
            Err("drawing needs breve-render".into())
        }
        let s = State {
            file: file.clone(),
            hosts: hosts("127.0.0.1".parse().unwrap(), 4000),
            render: &drawn,
            pdf: &failed,
        };
        let reply = ask(&s, "POST", "/pdf", None, GOOD);
        assert_eq!(reply.status, 500);
        assert_eq!(body(&reply)["error"], "drawing needs breve-render");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), GOOD);
    }

    #[test]
    fn a_drawing_that_fails_says_why() {
        fn missing(_: &str) -> Result<Vec<String>, String> {
            Err("drawing needs breve-render".into())
        }
        let s = State {
            file: scratch(GOOD),
            hosts: hosts("127.0.0.1".parse().unwrap(), 4000),
            render: &missing,
            pdf: &engraved,
        };
        let reply = ask(&s, "POST", "/save", None, GOOD);
        assert_eq!(reply.status, 200);
        assert_eq!(body(&reply)["error"], "drawing needs breve-render");
    }

    #[test]
    fn other_hosts_and_sites_are_refused() {
        let file = scratch(GOOD);
        let s = state(file.clone());
        for host in [None, Some("evil.example:4000"), Some("127.0.0.1:4001")] {
            let reply = handle(
                &s,
                &Request {
                    method: "GET",
                    path: "/score",
                    host,
                    origin: None,
                    body: "",
                },
            );
            assert_eq!(reply.status, 403, "{host:?}");
        }
        let reply = ask(&s, "POST", "/save", Some("https://evil.example"), "x");
        assert_eq!(reply.status, 403);
        assert_eq!(std::fs::read_to_string(file).unwrap(), GOOD);
        let local = handle(
            &s,
            &Request {
                method: "GET",
                path: "/score",
                host: Some("localhost:4000"),
                origin: None,
                body: "",
            },
        );
        assert_eq!(local.status, 200);
    }

    #[test]
    fn the_address_decides_the_hosts_and_the_url() {
        let any: IpAddr = "0.0.0.0".parse().unwrap();
        assert_eq!(hosts(any, 8090), ["127.0.0.1:8090", "localhost:8090"]);
        assert_eq!(url(any, 8090), "http://127.0.0.1:8090/");
        let lan: IpAddr = "192.168.1.20".parse().unwrap();
        assert_eq!(
            hosts(lan, 8090),
            ["127.0.0.1:8090", "localhost:8090", "192.168.1.20:8090"]
        );
        assert_eq!(url(lan, 8090), "http://192.168.1.20:8090/");
        let v6: IpAddr = "::1".parse().unwrap();
        assert_eq!(hosts(v6, 8090)[2], "[::1]:8090");
        assert_eq!(url(v6, 8090), "http://[::1]:8090/");
    }

    #[test]
    fn unknown_paths_and_methods_are_refused() {
        let s = state(scratch(GOOD));
        assert_eq!(ask(&s, "GET", "/etc/passwd", None, "").status, 404);
        assert_eq!(ask(&s, "GET", "/save", None, "").status, 405);
        assert_eq!(ask(&s, "DELETE", "/score", None, "").status, 405);
    }
}
