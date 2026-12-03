//! Offline-URL-Heuristik: Host/Pfad → [`LinkCategory`]. Keine Netzaufrufe.

use crate::core::models::LinkCategory;

/// Extrahiert Host (ohne `www.`) und Pfad (lowercase) aus einer http(s)-URL.
pub fn host_and_path(url: &str) -> Option<(String, String)> {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .or_else(|| trimmed.strip_prefix("HTTPS://"))
        .or_else(|| trimmed.strip_prefix("HTTP://"))?;
    let (authority, after) = match rest.split_once('/') {
        Some((a, p)) => (a, p),
        None => (rest, ""),
    };
    let host = authority
        .split('@')
        .next_back()?
        .split(':')
        .next()?
        .trim()
        .to_lowercase();
    if host.is_empty() {
        return None;
    }
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    let path = {
        let path_only = after.split(['?', '#']).next().unwrap_or("");
        format!("/{path_only}").to_lowercase()
    };
    Some((host, path))
}

/// Leitet einen brauchbaren Titel aus der URL ab, wenn keiner angegeben ist.
pub fn title_from_url(url: &str) -> String {
    let Some((host, path)) = host_and_path(url) else {
        return url.trim().to_string();
    };
    let segment = path
        .trim_matches('/')
        .rsplit('/')
        .find(|s| !s.is_empty() && *s != "watch" && *s != "status" && *s != "p")
        .unwrap_or("");
    if segment.is_empty() || segment.starts_with('?') {
        return host;
    }
    // YouTube-Watch-IDs / UUIDs nicht als Titel verwenden.
    if segment.len() <= 12
        && segment
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        || segment.contains('=')
    {
        return host;
    }
    let pretty = percent_decode(segment)
        .replace(['-', '_', '+'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if pretty.is_empty() {
        host
    } else {
        format!("{pretty} · {host}")
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Klassifiziert eine URL anhand Host und Pfad.
pub fn classify_url(url: &str) -> LinkCategory {
    let Some((host, path)) = host_and_path(url) else {
        return LinkCategory::Other;
    };

    if is_song(&host, &path) {
        return LinkCategory::Song;
    }
    if is_youtube_video(&host, &path) {
        return LinkCategory::YoutubeVideo;
    }
    // Artikel vor Social: Medium-Pfade beginnen oft mit `/@autor/…`.
    if is_article(&host, &path) {
        return LinkCategory::Article;
    }
    if is_social(&host, &path) {
        return LinkCategory::SocialPost;
    }
    LinkCategory::Webpage
}

fn is_youtube_video(host: &str, path: &str) -> bool {
    let youtube = matches!(
        host,
        "youtube.com" | "m.youtube.com" | "youtu.be" | "youtube-nocookie.com"
    );
    if !youtube {
        return false;
    }
    if host == "youtu.be" {
        return true;
    }
    path.starts_with("/watch")
        || path.starts_with("/shorts/")
        || path.starts_with("/live/")
        || path.starts_with("/embed/")
        || path.starts_with("/v/")
}

fn is_song(host: &str, path: &str) -> bool {
    if host == "music.youtube.com" {
        return path.starts_with("/watch")
            || path.starts_with("/playlist")
            || path.starts_with("/browse");
    }
    if host == "open.spotify.com" || host == "spotify.com" || host.ends_with(".spotify.com") {
        return path.starts_with("/track/")
            || path.starts_with("/album/")
            || path.starts_with("/playlist/")
            || path.starts_with("/episode/")
            || path.starts_with("/show/");
    }
    if host == "soundcloud.com" || host.ends_with(".soundcloud.com") {
        return path.matches('/').count() >= 2;
    }
    if host == "music.apple.com" || host == "itunes.apple.com" {
        return path.contains("/album/") || path.contains("/song/") || path.contains("i=");
    }
    if host.ends_with(".bandcamp.com") || host == "bandcamp.com" {
        return path.starts_with("/track/") || path.starts_with("/album/");
    }
    matches!(
        host,
        "deezer.com" | "www.deezer.com" | "tidal.com" | "listen.tidal.com"
    ) && (path.contains("/track/") || path.contains("/album/") || path.contains("/playlist/"))
}

fn is_social(host: &str, path: &str) -> bool {
    if matches!(host, "twitter.com" | "x.com" | "mobile.twitter.com") {
        return path.contains("/status/") || path.matches('/').count() >= 1;
    }
    if host == "bsky.app" || host.ends_with(".bsky.social") {
        return path.starts_with("/profile/") || path.contains("/post/");
    }
    if host == "instagram.com" || host == "www.instagram.com" {
        return path.starts_with("/p/")
            || path.starts_with("/reel/")
            || path.starts_with("/tv/")
            || path.starts_with("/stories/");
    }
    if host == "facebook.com"
        || host == "www.facebook.com"
        || host == "fb.com"
        || host == "m.facebook.com"
    {
        return path.contains("/posts/")
            || path.contains("/permalink")
            || path.starts_with("/story.php")
            || path.contains("/photo");
    }
    if host == "linkedin.com" || host == "www.linkedin.com" {
        return path.starts_with("/posts/")
            || path.starts_with("/feed/update/")
            || path.starts_with("/pulse/");
    }
    if host == "reddit.com" || host == "www.reddit.com" || host == "old.reddit.com" {
        return path.starts_with("/r/")
            && (path.contains("/comments/") || path.matches('/').count() >= 2);
    }
    // Mastodon-/ActivityPub: /@user/123456… oder /users/…/statuses/…
    if path.starts_with("/@") {
        let rest = path.trim_start_matches("/@");
        if let Some((_, status)) = rest.split_once('/') {
            let status = status.trim_matches('/');
            if !status.is_empty() && status.chars().all(|c| c.is_ascii_digit()) {
                return true;
            }
        }
    }
    path.starts_with("/users/") && path.contains("/statuses/")
}

fn is_article(host: &str, path: &str) -> bool {
    if host == "medium.com" || host.ends_with(".medium.com") {
        return true;
    }
    if host.ends_with(".substack.com") || host == "substack.com" {
        return path.starts_with("/p/") || path.contains("/p/");
    }
    if host == "dev.to" || host == "hashnode.dev" || host.ends_with(".hashnode.dev") {
        return true;
    }
    if host == "ghost.io" || host.ends_with(".ghost.io") {
        return true;
    }
    path.contains("/article/")
        || path.contains("/articles/")
        || path.contains("/blog/")
        || path.contains("/posts/")
        || path.contains("/news/")
        || path.contains("/story/")
}

/// Normalisiert und prüft eine Bookmark-URL (nur http/https).
pub fn normalize_url(raw: &str) -> Result<String, String> {
    let url = raw.trim();
    if url.is_empty() {
        return Err("URL darf nicht leer sein".into());
    }
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err("Nur http(s)-URLs sind erlaubt".into());
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("URL enthält ungültige Zeichen".into());
    }
    if url.len() > 2048 {
        return Err("URL ist zu lang (max. 2048 Zeichen)".into());
    }
    if host_and_path(url).is_none() {
        return Err("URL ist ungültig".into());
    }
    Ok(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_hosts() {
        assert_eq!(
            classify_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            LinkCategory::YoutubeVideo
        );
        assert_eq!(
            classify_url("https://youtu.be/dQw4w9WgXcQ"),
            LinkCategory::YoutubeVideo
        );
        assert_eq!(
            classify_url("https://music.youtube.com/watch?v=abc"),
            LinkCategory::Song
        );
        assert_eq!(
            classify_url("https://open.spotify.com/track/abc123"),
            LinkCategory::Song
        );
        assert_eq!(
            classify_url("https://soundcloud.com/artist/track-name"),
            LinkCategory::Song
        );
        assert_eq!(
            classify_url("https://music.apple.com/de/album/foo/123?i=456"),
            LinkCategory::Song
        );
        assert_eq!(
            classify_url("https://artist.bandcamp.com/track/song"),
            LinkCategory::Song
        );
        assert_eq!(
            classify_url("https://x.com/user/status/123"),
            LinkCategory::SocialPost
        );
        assert_eq!(
            classify_url("https://bsky.app/profile/alice.bsky.social/post/abc"),
            LinkCategory::SocialPost
        );
        assert_eq!(
            classify_url("https://www.instagram.com/p/ABC123/"),
            LinkCategory::SocialPost
        );
        assert_eq!(
            classify_url("https://www.reddit.com/r/rust/comments/abc/title/"),
            LinkCategory::SocialPost
        );
        assert_eq!(
            classify_url("https://medium.com/@author/my-post-abc"),
            LinkCategory::Article
        );
        assert_eq!(
            classify_url("https://example.substack.com/p/hello-world"),
            LinkCategory::Article
        );
        assert_eq!(
            classify_url("https://news.example.com/blog/hello"),
            LinkCategory::Article
        );
        assert_eq!(
            classify_url("https://example.com/about"),
            LinkCategory::Webpage
        );
        assert_eq!(
            classify_url("ftp://files.example.com/a"),
            LinkCategory::Other
        );
    }

    #[test]
    fn normalizes_and_rejects() {
        assert!(normalize_url("https://example.com/a").is_ok());
        assert!(normalize_url("http://example.com").is_ok());
        assert!(normalize_url("example.com").is_err());
        assert!(normalize_url("https://ex ample.com").is_err());
        assert!(normalize_url("").is_err());
    }

    #[test]
    fn title_fallback() {
        let t = title_from_url("https://docs.example.com/guide/getting-started");
        assert!(t.contains("getting started") || t.contains("docs.example.com"));
        assert_eq!(title_from_url("https://example.com/"), "example.com");
    }
}
