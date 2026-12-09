//! A static file server for the web build, enough for a browser.

/// The port served on when none is asked for.
pub const PORT: u16 = 8080;

/// The port `args` ask to serve on, `--port N` or `--port=N`, or
/// [`PORT`].
///
/// # Errors
///
/// When `--port` has no value, or one that is not a port number.
pub fn port(args: &[String]) -> Result<u16, String> {
    let given = args.iter().enumerate().find_map(|(at, arg)| {
        if arg == "--port" {
            Some(args.get(at.saturating_add(1)).map_or("", String::as_str))
        } else {
            arg.strip_prefix("--port=")
        }
    });
    given.map_or(Ok(PORT), |value| {
        value
            .parse()
            .map_err(|_| format!("--port wants a port number, not {value:?}"))
    })
}

/// Whether a request header line asks for the connection to be closed
/// after the answer: `Connection: close`.
#[must_use]
pub fn asks_to_close(header: &str) -> bool {
    header.split_once(':').is_some_and(|(name, value)| {
        name.trim().eq_ignore_ascii_case("connection")
            && value
                .split(',')
                .any(|token| token.trim().eq_ignore_ascii_case("close"))
    })
}

/// The content type of a file.
#[must_use]
pub fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, ext)| ext) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// The file a request line asks for, below the served folder, or `None`
/// for anything but a plain GET inside it.
#[must_use]
pub fn requested(request_line: &str) -> Option<String> {
    let mut parts = request_line.split_whitespace();
    let (method, path) = (parts.next()?, parts.next()?);
    let path = path
        .split('?')
        .next()
        .unwrap_or_default()
        .trim_start_matches('/');
    if method != "GET" || path.split('/').any(|part| part == "..") {
        return None;
    }
    Some(if path.is_empty() {
        "index.html".into()
    } else {
        path.into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_files_inside_the_folder() {
        assert_eq!(requested("GET / HTTP/1.1").as_deref(), Some("index.html"));
        assert_eq!(requested("GET /a.js?v=1 HTTP/1.1").as_deref(), Some("a.js"));
        assert_eq!(requested("GET /../secret HTTP/1.1"), None);
        assert_eq!(requested("POST / HTTP/1.1"), None);
        assert_eq!(requested(""), None);
        assert_eq!(content_type("x.wasm"), "application/wasm");
        assert_eq!(content_type("x.html"), "text/html; charset=utf-8");
        assert_eq!(content_type("x.js"), "text/javascript");
        assert_eq!(content_type("x"), "application/octet-stream");
    }

    #[test]
    fn a_client_asks_to_close_with_connection_close() {
        assert!(asks_to_close("Connection: close\r\n"));
        assert!(asks_to_close("connection: Keep-Alive, Close\r\n"));
        assert!(!asks_to_close("Connection: keep-alive\r\n"));
        assert!(!asks_to_close("X-Note: close\r\n"));
        assert!(!asks_to_close("\r\n"));
    }

    #[test]
    fn serves_on_the_port_asked_for_or_8080() {
        let args = |line: &str| {
            line.split_whitespace()
                .map(String::from)
                .collect::<Vec<_>>()
        };
        assert_eq!(port(&args("serve")), Ok(8080));
        assert_eq!(port(&args("serve --port 9000")), Ok(9000));
        assert_eq!(port(&args("serve --port=3000")), Ok(3000));
        assert!(port(&args("serve --port")).is_err());
        assert!(port(&args("serve --port eighty")).is_err());
        assert!(port(&args("serve --port 70000")).is_err());
    }
}
