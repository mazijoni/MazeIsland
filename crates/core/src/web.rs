//! Reads the two things the app wants from a web page: its title and where its icons are.

/// `title`, then one icon address per line, best first. Addresses are as written in the page, so possibly relative.
pub fn page(html: &str) -> String {
    // Same length as the original, so positions found in one fit the other.
    let lower = html.to_ascii_lowercase();
    let mut icons: Vec<(u32, String)> = Vec::new();
    let mut at = 0;
    while let Some(start) = lower[at..].find("<link").map(|i| i + at + 5) {
        let end = tag_end(&html[start..]) + start;
        at = end;
        let tag = attributes(&html[start..end]);
        let get = |name: &str| {
            tag.iter()
                .find(|(k, _)| k == name)
                .map_or("", |(_, v)| v.as_str())
        };
        let rel = get("rel").to_ascii_lowercase();
        let apple = rel.contains("apple-touch-icon");
        if !apple && !rel.split_ascii_whitespace().any(|w| w == "icon") {
            continue;
        }
        let href = get("href").trim();
        let path = href
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        // data: addresses are never the good icon.
        if href.is_empty() || href.starts_with("data:") {
            continue;
        }
        let svg = get("type").contains("svg") || path.ends_with(".svg");
        let stated = get("sizes")
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse::<u32>().ok())
            .max();
        icons.push((
            stated
                .unwrap_or(if svg {
                    150
                } else if apple {
                    180
                } else {
                    32
                })
                .min(1024),
            href.replace('\n', ""),
        ));
    }
    icons.sort_by_key(|i| std::cmp::Reverse(i.0));
    let mut out = title(html, &lower);
    for (_, href) in icons.iter().take(8) {
        out.push('\n');
        out += &decode(href);
    }
    out
}

/// Where the first `<link rel="...">` of this kind points.
pub fn link(html: &str, rel: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut at = 0;
    while let Some(start) = lower[at..].find("<link").map(|i| i + at + 5) {
        let end = tag_end(&html[start..]) + start;
        at = end;
        let tag = attributes(&html[start..end]);
        let get = |k: &str| {
            tag.iter()
                .find(|(n, _)| n == k)
                .map_or("", |(_, v)| v.as_str())
        };
        if get("rel").eq_ignore_ascii_case(rel) {
            return decode(get("href")).trim().to_string();
        }
    }
    String::new()
}

/// The content of `<meta property="name">` or `<meta name="name">`.
pub fn meta(html: &str, name: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut at = 0;
    while let Some(start) = lower[at..].find("<meta").map(|i| i + at + 5) {
        let end = tag_end(&html[start..]) + start;
        at = end;
        let tag = attributes(&html[start..end]);
        let get = |k: &str| tag.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        if get("property")
            .or(get("name"))
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
        {
            return decode(get("content").unwrap_or("")).trim().to_string();
        }
    }
    String::new()
}

fn title(html: &str, lower: &str) -> String {
    let Some(open) = lower.find("<title") else {
        return String::new();
    };
    let start = open + tag_end(&html[open..]);
    let start = (start + 1).min(html.len());
    let end = lower[start..]
        .find("</title")
        .map_or(html.len(), |i| i + start);
    let words: Vec<&str> = html[start..end].split_whitespace().collect();
    decode(&words.join(" ")).chars().take(200).collect()
}

/// Where the tag's `>` is, skipping any inside quotes.
fn tag_end(s: &str) -> usize {
    let mut quote = None;
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (None, '>') => return i,
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if q == c => quote = None,
            _ => {}
        }
    }
    s.len()
}

fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = tag.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
    while !rest.is_empty() {
        let name_end = rest
            .find(|c: char| c == '=' || c.is_whitespace() || c == '/')
            .unwrap_or(rest.len());
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            if let Some(q) = after.chars().next().filter(|c| matches!(c, '"' | '\'')) {
                let end = after[1..].find(q).map_or(after.len(), |i| i + 1);
                value = &after[1..end];
                rest = after.get(end + 1..).unwrap_or("");
            } else {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                value = &after[..end];
                rest = &after[end..];
            }
        }
        if !name.is_empty() {
            out.push((name, value.to_string()));
        }
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
    }
    out
}

/// The handful of character codes that show up in titles and addresses.
fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        rest = &rest[i..];
        let end = rest
            .char_indices()
            .take(12)
            .find(|&(_, c)| c == ';')
            .map(|(j, _)| j);
        let decoded = end.and_then(|j| {
            let code = &rest[1..j];
            match code {
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "nbsp" => Some(' '),
                "ndash" => Some('–'),
                "mdash" => Some('—'),
                "aring" => Some('å'),
                "oslash" => Some('ø'),
                "aelig" => Some('æ'),
                _ => {
                    let n = code.strip_prefix('#')?;
                    let n = match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(n).filter(|c| !c.is_control())
                }
            }
        });
        match (decoded, end) {
            (Some(c), Some(j)) => {
                out.push(c);
                rest = &rest[j + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::page;

    #[test]
    fn finds_the_title_and_the_best_icon_first() {
        let html = r#"<!doctype html><HTML><head><title data-x="a>b">
            VG &#8211; Nyheter &amp; sport </title>
            <link rel="shortcut icon" href="/favicon.ico">
            <link rel=icon type="image/svg+xml" href="/icon.svg">
            <link href='https://cdn.example/i-192.png?a=1&amp;b=2' sizes="192x192" rel="icon"/>
            <LINK REL="apple-touch-icon" HREF="touch.png">
            <link rel="mask-icon" href="/mask.png"><link rel="stylesheet" href="a.css"><link rel="icon" href="data:,">"#;
        assert_eq!(
            page(html).lines().collect::<Vec<_>>(),
            [
                "VG – Nyheter & sport",
                "https://cdn.example/i-192.png?a=1&b=2",
                "touch.png",
                "/icon.svg",
                "/favicon.ico"
            ]
        );
    }

    #[test]
    fn reads_preview_information() {
        let html = r#"<META content="https://i.example/a.jpg?x=1&amp;y=2" property="og:image"><meta name='description' content='Hei'>"#;
        assert_eq!(
            super::meta(html, "og:image"),
            "https://i.example/a.jpg?x=1&y=2"
        );
        assert_eq!(super::meta(html, "description"), "Hei");
        assert_eq!(super::meta(html, "og:title"), "");
        assert_eq!(
            super::link("<link href=/app.json rel=manifest>", "manifest"),
            "/app.json"
        );
        assert_eq!(super::meta("<meta property=og:image", "og:image"), "");
    }

    #[test]
    fn broken_pages_are_no_problem() {
        for html in [
            "",
            "<link",
            "<link rel=icon href=",
            "<title",
            "<title>x",
            "<link rel='icon href=\"a",
            "&#xZZ;&",
            "<title>&#0;&æøå😀",
            "<LİNK rel=icon href=/a>",
        ] {
            page(html);
        }
        assert_eq!(page("<title>Bare tekst"), "Bare tekst");
        assert_eq!(page("no tags at all"), "");
    }
}
