const LOCAL_HOSTS: &[&str] = &["localhost", "127.0.0.1", "[::1]"];
const SCHEME_END: &str = "://";
const REGEX_SPECIALS: &str = r".*+?^${}()|[]\";
const PERCENT_DIGITS: usize = 2;
const HEX_RADIX: u32 = 16;

/// shortcut: a hand-rolled reader of the http(s) URLs a dev server serves, not a full URL parser; bring in the `url`
/// crate if scripts come from other schemes.
pub fn split_origin(url: &str) -> Option<(&str, &str)> {
    let scheme_end = url.find(SCHEME_END)? + SCHEME_END.len();
    let path_start = url[scheme_end..]
        .find(['/', '?', '#'])
        .map_or(url.len(), |at| scheme_end + at);
    Some(url.split_at(path_start))
}

pub fn origin_of(url: &str) -> Option<&str> {
    split_origin(url).map(|(origin, _)| origin)
}

fn without_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// The decoded path of a URL, or the text itself when it is no URL.
pub fn path_of(url: &str) -> String {
    let path = split_origin(url).map_or(url, |(_, rest)| without_query(rest));
    percent_decode(path)
}

pub fn percent_decode(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let digits = (byte == b'%')
            .then(|| after.get(..PERCENT_DIGITS))
            .flatten()
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, HEX_RADIX).ok());
        match digits {
            Some(decoded) => {
                bytes.push(decoded);
                rest = &after[PERCENT_DIGITS..];
            }
            None => {
                bytes.push(byte);
                rest = after;
            }
        }
    }
    String::from_utf8(bytes).unwrap_or_else(|_| text.to_owned())
}

fn host_of(url: &str) -> Option<&str> {
    let (_, authority) = origin_of(url)?.split_once(SCHEME_END)?;
    let host = match authority.rsplit_once(':') {
        Some((host, port))
            if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            host
        }
        _ => authority,
    };
    Some(host)
}

pub fn is_local(url: &str) -> bool {
    host_of(url).is_some_and(|host| LOCAL_HOSTS.contains(&host))
}

/// The last part of the URL's path, or the path itself when it has none.
pub fn file_name(url: &str) -> String {
    let path = path_of(url);
    path.rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or(&path)
        .to_owned()
}

/// A source named in a map, as a full URL beside the script it came with.
pub fn resolve_source(source: &str, source_root: Option<&str>, script_url: &str) -> String {
    let root = source_root.unwrap_or_default();
    let separator = if root.is_empty() || root.ends_with('/') {
        ""
    } else {
        "/"
    };
    let joined = format!("{root}{separator}{source}");
    if joined.contains(SCHEME_END) {
        return joined;
    }
    let Some((origin, rest)) = split_origin(script_url) else {
        return joined;
    };
    let base = if joined.starts_with('/') {
        ""
    } else {
        without_query(rest)
            .rsplit_once('/')
            .map_or("", |(folder, _)| folder)
    };
    format!("{origin}{}", normalized_path(&format!("{base}/{joined}")))
}

fn normalized_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

/// Matches the script with any query, since dev servers add `?t=` when a module is reloaded.
pub fn script_url_pattern(url: &str) -> String {
    let escaped: String = without_query(url)
        .chars()
        .flat_map(|char| {
            let escape = REGEX_SPECIALS.contains(char).then_some('\\');
            escape.into_iter().chain([char])
        })
        .collect();
    format!("^{escaped}([?#].*)?$")
}

pub fn is_library_source(url: &str) -> bool {
    url.contains("/node_modules/")
}

/// What the dev server serves for itself (`/@vite/client`, `/@id/…`, `__vite-optional-peer-dep:…`), not the project.
pub fn is_internal_source(url: &str) -> bool {
    let path = path_of(url);
    path.starts_with("/@") || url.contains("__vite") || !path.starts_with('/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_origins_paths_and_local_hosts() {
        assert_eq!(
            origin_of("http://localhost:5173/src/a.ts?t=1"),
            Some("http://localhost:5173")
        );
        assert_eq!(
            path_of("http://localhost:5173/src/a%20b.ts?t=1#x"),
            "/src/a b.ts"
        );
        assert_eq!(path_of("webpack://app/./a.ts"), "/./a.ts");
        assert_eq!(path_of("a.ts"), "a.ts");
        assert!(is_local("http://127.0.0.1:3000/"));
        assert!(is_local("http://[::1]:3000/"));
        assert!(is_local("http://localhost/"));
        assert!(!is_local("https://example.com/"));
    }

    #[test]
    fn resolves_sources_beside_their_script() {
        let script = "http://localhost:5173/src/pages/app.tsx?t=1";

        assert_eq!(
            resolve_source("app.tsx", None, script),
            "http://localhost:5173/src/pages/app.tsx"
        );
        assert_eq!(
            resolve_source("../lib/a.ts", Some("./"), script),
            "http://localhost:5173/src/lib/a.ts"
        );
        assert_eq!(
            resolve_source("/abs.ts", None, script),
            "http://localhost:5173/abs.ts"
        );
        assert_eq!(
            resolve_source("webpack://x/a.ts", None, script),
            "webpack://x/a.ts"
        );
        assert_eq!(
            resolve_source("a.ts", Some("/src"), script),
            "http://localhost:5173/src/a.ts"
        );
    }

    #[test]
    fn matches_a_script_with_any_query() {
        assert_eq!(
            script_url_pattern("http://h/a.b.js?t=2"),
            r"^http://h/a\.b\.js([?#].*)?$"
        );
        assert!(is_internal_source("http://h/@vite/client"));
        assert!(!is_internal_source("http://h/src/main.ts"));
    }
}
