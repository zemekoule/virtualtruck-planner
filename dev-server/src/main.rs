//! Serves the app's commands over HTTP so the UI can run in a browser during development.
use planner_core::Planner;
use serde_json::{json, Value};
use tiny_http::{Header, Response, Server};

// The Vite proxy keeps the browser's Origin, compose publishes the UI only on the host's loopback.
const ALLOWED_ORIGINS: [&str; 2] = ["http://localhost:5190", "http://127.0.0.1:5190"];

fn main() {
    let server = Server::http("0.0.0.0:8787").expect("port 8787");
    let planner = Planner::default();
    println!("dev-server: http://0.0.0.0:8787/api/<command>");
    for mut request in server.incoming_requests() {
        let header = |name: &'static str| {
            request.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_string())
        };
        let (origin, content_type) = (header("Origin"), header("Content-Type"));
        let mut body = Vec::new();
        let body = request.as_reader().read_to_end(&mut body).map(|_| body);
        let incoming = Incoming {
            method: request.method().as_str(),
            url: request.url(),
            origin: origin.as_deref(),
            content_type: content_type.as_deref(),
            body,
        };
        let (status, payload) = handle(incoming, |cmd, args| planner.call(cmd, args));
        let json = Header::from_bytes("Content-Type", "application/json").unwrap();
        let _ = request.respond(Response::from_string(payload.to_string()).with_status_code(status).with_header(json));
    }
}

struct Incoming<'a> {
    method: &'a str,
    url: &'a str,
    origin: Option<&'a str>,
    content_type: Option<&'a str>,
    body: std::io::Result<Vec<u8>>,
}

fn handle(req: Incoming, call: impl FnOnce(&str, Value) -> Result<Value, String>) -> (u16, Value) {
    match command(req) {
        Ok((cmd, args)) => match call(&cmd, args) {
            Ok(value) => (200, value),
            Err(error) => (400, json!({ "error": error })),
        },
        Err((status, error)) => (status, json!({ "error": error })),
    }
}

fn command(req: Incoming) -> Result<(String, Value), (u16, &'static str)> {
    let cmd = req.url.strip_prefix("/api/").filter(|c| !c.is_empty() && c.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'));
    let cmd = cmd.ok_or((404, "Neznámá cesta."))?;
    if req.method != "POST" {
        return Err((405, "Povolená je jen metoda POST."));
    }
    if !req.origin.is_some_and(|o| ALLOWED_ORIGINS.contains(&o)) {
        return Err((403, "Nepovolený původ požadavku."));
    }
    if !req.content_type.is_some_and(is_json) {
        return Err((415, "Tělo musí mít typ application/json."));
    }
    let body = req.body.map_err(|_| (400, "Tělo požadavku nejde přečíst."))?;
    match serde_json::from_slice(&body) {
        Ok(args @ Value::Object(_)) => Ok((cmd.to_string(), args)),
        _ => Err((400, "Tělo musí být objekt JSON.")),
    }
}

fn is_json(content_type: &str) -> bool {
    let mut parts = content_type.split(';').map(str::trim);
    let media_type = parts.next().unwrap_or_default();
    media_type.eq_ignore_ascii_case("application/json")
        && parts.all(|p| match p.split_once('=') {
            Some((name, value)) if name.trim().eq_ignore_ascii_case("charset") => {
                value.trim().trim_matches('"').eq_ignore_ascii_case("utf-8")
            }
            _ => false,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn valid() -> Incoming<'static> {
        Incoming {
            method: "POST",
            url: "/api/list_saves",
            origin: Some("http://localhost:5190"),
            content_type: Some("application/json"),
            body: Ok(br#"{"ets2Dir":"/ets2"}"#.to_vec()),
        }
    }

    fn run(req: Incoming) -> (u16, Value, Vec<(String, Value)>) {
        let calls = RefCell::new(Vec::new());
        let (status, payload) = handle(req, |cmd, args| {
            calls.borrow_mut().push((cmd.to_string(), args));
            Ok(json!("ok"))
        });
        (status, payload, calls.into_inner())
    }

    #[test]
    fn passes_valid_request_to_core() {
        for (origin, content_type) in [
            ("http://localhost:5190", "application/json"),
            ("http://127.0.0.1:5190", "application/json; charset=utf-8"),
            ("http://localhost:5190", "Application/JSON;charset=\"UTF-8\""),
        ] {
            let (status, payload, calls) = run(Incoming { origin: Some(origin), content_type: Some(content_type), ..valid() });
            assert_eq!((status, payload), (200, json!("ok")), "{origin} {content_type}");
            assert_eq!(calls, vec![("list_saves".to_string(), json!({ "ets2Dir": "/ets2" }))]);
        }
    }

    #[test]
    fn core_error_keeps_error_field() {
        let (status, payload) = handle(valid(), |_, _| Err("Chybí ets2Dir.".to_string()));
        assert_eq!((status, payload), (400, json!({ "error": "Chybí ets2Dir." })));
    }

    #[test]
    fn rejects_before_calling_core() {
        let read_error = || Err(std::io::Error::other("broken"));
        let cases: Vec<(&str, Incoming, u16)> = vec![
            ("GET", Incoming { method: "GET", ..valid() }, 405),
            ("OPTIONS", Incoming { method: "OPTIONS", ..valid() }, 405),
            ("outside /api", Incoming { url: "/list_saves", ..valid() }, 404),
            ("empty command", Incoming { url: "/api/", ..valid() }, 404),
            ("nested path", Incoming { url: "/api/list_saves/x", ..valid() }, 404),
            ("query string", Incoming { url: "/api/list_saves?x=1", ..valid() }, 404),
            ("traversal", Incoming { url: "/api/../list_saves", ..valid() }, 404),
            ("missing origin", Incoming { origin: None, ..valid() }, 403),
            ("null origin", Incoming { origin: Some("null"), ..valid() }, 403),
            ("foreign origin", Incoming { origin: Some("http://evil.example"), ..valid() }, 403),
            ("other port", Incoming { origin: Some("http://localhost:8787"), ..valid() }, 403),
            ("https scheme", Incoming { origin: Some("https://localhost:5190"), ..valid() }, 403),
            ("origin with path", Incoming { origin: Some("http://localhost:5190/"), ..valid() }, 403),
            ("missing content type", Incoming { content_type: None, ..valid() }, 415),
            ("text/plain", Incoming { content_type: Some("text/plain"), ..valid() }, 415),
            ("form", Incoming { content_type: Some("application/x-www-form-urlencoded"), ..valid() }, 415),
            ("json prefix", Incoming { content_type: Some("application/jsonx"), ..valid() }, 415),
            ("other charset", Incoming { content_type: Some("application/json; charset=latin1"), ..valid() }, 415),
            ("unknown parameter", Incoming { content_type: Some("application/json; foo=bar"), ..valid() }, 415),
            ("unreadable body", Incoming { body: read_error(), ..valid() }, 400),
            ("empty body", Incoming { body: Ok(Vec::new()), ..valid() }, 400),
            ("invalid json", Incoming { body: Ok(b"{".to_vec()), ..valid() }, 400),
            ("invalid utf-8", Incoming { body: Ok(vec![0xff, 0xfe]), ..valid() }, 400),
            ("json null", Incoming { body: Ok(b"null".to_vec()), ..valid() }, 400),
            ("json array", Incoming { body: Ok(b"[]".to_vec()), ..valid() }, 400),
        ];
        for (name, req, expected) in cases {
            let (status, payload, calls) = run(req);
            assert_eq!(status, expected, "{name}");
            assert!(payload["error"].is_string(), "{name}");
            assert!(calls.is_empty(), "{name}");
        }
    }
}
