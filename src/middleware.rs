use axum::{
    body::{to_bytes, Body},
    extract::Request,
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use rand::{distributions::Alphanumeric, Rng};

pub const CSRF_COOKIE: &str = "csrf";

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let cookie = headers.get(header::COOKIE)?.to_str().ok()?;
    cookie.split(';').find_map(|part| {
        let (k, v) = part.trim().split_once('=')?;
        if k.trim() == name { Some(v.trim().to_string()) } else { None }
    })
}

fn origin_allowed(headers: &HeaderMap) -> bool {
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if host.is_empty() {
        return false;
    }
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        return origin == format!("https://{host}") || origin == format!("http://{host}");
    }
    if let Some(site) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        return site == "same-origin" || site == "none";
    }
    false
}

fn form_token(headers: &HeaderMap, body: &[u8]) -> Option<String> {
    if let Some(t) = headers.get("x-csrf-token").and_then(|v| v.to_str().ok()) {
        return Some(t.to_string());
    }
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if ct.starts_with("application/x-www-form-urlencoded") {
        let s = std::str::from_utf8(body).ok()?;
        return s.split('&').find_map(|p| {
            let (k, v) = p.split_once('=')?;
            if k == "csrf" { Some(v.replace('+', " ")) } else { None }
        });
    }
    if ct.starts_with("multipart/form-data") {
        let needle = b"name=\"csrf\"";
        let pos = body.windows(needle.len()).position(|w| w == needle)?;
        let rest = &body[pos + needle.len()..];
        let sep = b"\r\n\r\n";
        let start = rest.windows(sep.len()).position(|w| w == sep)? + sep.len();
        let end = rest[start..].windows(2).position(|w| w == b"\r\n")? + start;
        return std::str::from_utf8(&rest[start..end])
            .ok()
            .map(|s| s.to_string());
    }
    None
}

fn tokens_match(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn is_secure(headers: &HeaderMap) -> bool {
    headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("https"))
        .unwrap_or(false)
}

pub async fn csrf_protect(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let safe = matches!(method, Method::GET | Method::HEAD | Method::OPTIONS);
    let secure = is_secure(req.headers());

    if !safe {
        if !origin_allowed(req.headers()) {
            return (StatusCode::FORBIDDEN, "cross-origin request rejected").into_response();
        }

        let cookie = match cookie_value(req.headers(), CSRF_COOKIE) {
            Some(c) => c,
            None => return (StatusCode::FORBIDDEN, "missing csrf cookie").into_response(),
        };

        let (parts, body) = req.into_parts();
        let bytes = match to_bytes(body, 12 * 1024 * 1024).await {
            Ok(b) => b,
            Err(_) => {
                return (StatusCode::PAYLOAD_TOO_LARGE, "request body too large").into_response()
            }
        };

        let valid = form_token(&parts.headers, &bytes)
            .map(|t| tokens_match(&t, &cookie))
            .unwrap_or(false);

        if !valid {
            return (StatusCode::FORBIDDEN, "invalid csrf token").into_response();
        }

        let req = Request::from_parts(parts, Body::from(bytes));
        return next.run(req).await;
    }

    let had_cookie = cookie_value(req.headers(), CSRF_COOKIE).is_some();
    let mut res = next.run(req).await;

    if !had_cookie {
        let token: String = rand::thread_rng()
            .sample_iter(&Alphanumeric)
            .take(48)
            .map(char::from)
            .collect();
        let mut cookie = format!("{CSRF_COOKIE}={token}; Path=/; SameSite=Lax");
        if secure {
            cookie.push_str("; Secure");
        }
        if let Ok(v) = HeaderValue::from_str(&cookie) {
            res.headers_mut().append(header::SET_COOKIE, v);
        }
    }

    res
}

pub async fn security_headers(req: Request, next: Next) -> Response {
    let secure = is_secure(req.headers());
    let mut res = next.run(req).await;
    let h = res.headers_mut();

    h.insert("X-Content-Type-Options", "nosniff".parse().unwrap());
    h.insert("X-Frame-Options", "DENY".parse().unwrap());
    h.insert(
        "Referrer-Policy",
        "strict-origin-when-cross-origin".parse().unwrap(),
    );
    h.insert(
        "Content-Security-Policy",
        "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' https: data:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'"
            .parse()
            .unwrap(),
    );

    if secure {
        h.insert(
            "Strict-Transport-Security",
            "max-age=63072000; includeSubDomains".parse().unwrap(),
        );
    }

    res
}
