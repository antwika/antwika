//! A static file server for the web build, enough for a browser.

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
}
