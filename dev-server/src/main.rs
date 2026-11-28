//! Serves the app's commands over HTTP so the UI can run in a browser during development.
use planner_core::Planner;
use tiny_http::{Header, Response, Server};

fn main() {
    let server = Server::http("0.0.0.0:8787").expect("port 8787");
    let planner = Planner::default();
    println!("dev-server: http://0.0.0.0:8787/api/<command>");
    for mut request in server.incoming_requests() {
        let cmd = request.url().trim_start_matches("/api/").to_string();
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let args = serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);
        let (status, payload) = match planner.call(&cmd, args) {
            Ok(value) => (200, value),
            Err(error) => (400, serde_json::json!({ "error": error })),
        };
        let json = Header::from_bytes("Content-Type", "application/json").unwrap();
        let _ = request.respond(Response::from_string(payload.to_string()).with_status_code(status).with_header(json));
    }
}
