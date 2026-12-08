#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::io::Read;
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::Duration;

pub const FONT_CATALOG: &[&str] = &[
    "Inter",
    "Roboto",
    "Poppins",
    "Montserrat",
    "Open Sans",
    "Lato",
    "Oswald",
    "Raleway",
    "Nunito",
    "Playfair Display",
    "Fira Code",
    "JetBrains Mono",
    "Space Grotesk",
    "Syne",
    "Clash Display",
    "General Sans",
    "Satoshi",
    "Cabinet Grotesk",
    "Plus Jakarta Sans",
    "Urbanist",
    "Outfit",
    "Sora",
    "Lexend",
    "Figtree",
    "Manrope",
    "Work Sans",
    "DM Sans",
    "Rubik",
    "Epilogue",
    "Archivo",
    "Bricolage Grotesque",
    "Chivo",
    "Cinzel",
    "Bebas Neue",
    "Red Hat Display",
    "Barlow",
    "Maven Pro",
    "Kanit",
    "Space Mono",
    "IBM Plex Sans",
    "IBM Plex Mono",
    "Overpass",
    "Titillium Web",
    "Exo 2",
    "Quantico",
    "Rajdhani",
    "Chakra Petch",
    "Michroma",
    "Audiowide",
    "Orbitron",
    "Cinzel Decorative",
    "Prompt",
    "Teko",
    "Comfortaa",
    "Caveat",
    "Righteous",
    "Permanent Marker",
    "Great Vibes",
    "Fredoka",
];

pub fn get_random_font_batch(count: usize, already_shown: &mut Vec<String>) -> Vec<String> {
    use std::time::SystemTime;
    let seed = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(123456789) as u64;

    let mut available: Vec<&str> = FONT_CATALOG
        .iter()
        .copied()
        .filter(|&f| !already_shown.iter().any(|s| s.eq_ignore_ascii_case(f)))
        .collect();

    if available.is_empty() {
        already_shown.clear();
        available = FONT_CATALOG.to_vec();
    }

    let mut rng = seed;
    let n = available.len();
    for i in (1..n).rev() {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let j = ((rng >> 32) as usize) % (i + 1);
        available.swap(i, j);
    }

    let chosen: Vec<String> = available
        .iter()
        .take(count)
        .map(|&s| s.to_string())
        .collect();
    for f in &chosen {
        already_shown.push(f.clone());
    }
    chosen
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontVariant {
    pub label: String,
    pub weight: u16,
    pub italic: bool,
    pub download_url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontSourceOption {
    Auto,
    GoogleFonts,
    Fontshare,
}

impl FontSourceOption {
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Auto => "Auto (Google + Fontshare)",
            Self::GoogleFonts => "Google Fonts (1500+ fonts)",
            Self::Fontshare => "Fontshare (Free Quality Fonts)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct VerifiedFont {
    pub display_name: String,
    pub family_name: String,
    pub source_name: &'static str,
    pub download_url: String,
    pub font_bytes: Vec<u8>,
    pub file_size_kb: usize,
}

#[derive(Clone, Debug)]
pub enum FontCheckState {
    Idle,
    Checking(String),
    Available(VerifiedFont),
    NotFound(String),
    Error(String),
}

pub fn validate_font_data(data: &[u8]) -> Result<(), String> {
    if data.len() < 12 {
        return Err("Payload too small to be a valid font (< 12 bytes)".to_string());
    }

    let magic = &data[0..4];
    let is_valid = magic == [0x00, 0x01, 0x00, 0x00]
        || magic == b"OTTO"
        || magic == b"true"
        || magic == b"ttcf";

    if !is_valid {
        return Err(format!(
            "Invalid font header magic: {:02x?} (expected TrueType or OpenType)",
            magic
        ));
    }

    let num_tables = u16::from_be_bytes([data[4], data[5]]);
    if num_tables == 0 || num_tables > 100 {
        return Err(format!("Unreasonable table count in font: {}", num_tables));
    }

    Ok(())
}

fn to_title_case(s: &str) -> String {
    let mut result = String::new();
    let mut capitalize_next = true;
    for c in s.chars() {
        if c.is_whitespace() || c == '-' || c == '_' {
            result.push(c);
            capitalize_next = true;
        } else if capitalize_next {
            result.extend(c.to_uppercase());
            capitalize_next = false;
        } else {
            result.extend(c.to_lowercase());
        }
    }
    result
}

fn to_kebab_case(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn url_encode(input: &str) -> String {
    let mut encoded = String::new();
    for b in input.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(b as char)
            }
            b' ' => encoded.push('+'),
            _ => encoded.push_str(&format!("%{:02X}", b)),
        }
    }
    encoded
}

fn extract_ttf_url(css: &str) -> Option<String> {
    let mut idx = 0;
    while let Some(pos) = css[idx..].find("url(") {
        let actual_pos = idx + pos;
        if let Some(end) = css[actual_pos..].find(')') {
            let actual_end = actual_pos + end;
            let raw = css[actual_pos + 4..actual_end]
                .trim()
                .trim_matches(|c| c == '\'' || c == '"');
            if raw.contains(".ttf") || raw.contains(".otf") {
                return Some(raw.to_string());
            }
            idx = actual_end + 1;
        } else {
            break;
        }
    }
    None
}

const MAX_CSS_BYTES: usize = 512 * 1024;
const TRUSTED_FONT_HOSTS: &[&str] = &[
    "fonts.googleapis.com",
    "fonts.gstatic.com",
    "api.fontshare.com",
    "cdn.fontshare.com",
];

fn is_disallowed_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            let o = v4.octets();
            let is_cgnat = o[0] == 100 && (64..=127).contains(&o[1]);
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || is_cgnat
        }
        std::net::IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_disallowed_ip(std::net::IpAddr::V4(v4));
            }
            let seg0 = v6.segments()[0];
            let is_unique_local = (seg0 & 0xfe00) == 0xfc00;
            let is_link_local = (seg0 & 0xffc0) == 0xfe80;
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || is_unique_local
                || is_link_local
        }
    }
}

pub fn validate_remote_font_url(url: &str, allowed_hosts: Option<&[&str]>) -> Result<(), String> {
    let trimmed = url.trim();
    let rest = trimmed.strip_prefix("https://").ok_or_else(|| {
        em624_driver::debug_log::log("SEC_FONT", "rejected non-HTTPS font URL");
        "Only HTTPS font URLs are permitted".to_string()
    })?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        em624_driver::debug_log::log("SEC_FONT", "rejected font URL with empty or userinfo host");
        return Err("Invalid font URL host".to_string());
    }

    let host_raw = if let Some(after_open) = authority.strip_prefix('[') {
        let end = after_open
            .find(']')
            .ok_or_else(|| "Malformed IPv6 host in font URL".to_string())?;
        &after_open[..end]
    } else if authority.matches(':').count() == 1 {
        authority.split(':').next().unwrap_or("")
    } else if authority.contains(':') {
        em624_driver::debug_log::log("SEC_FONT", "rejected malformed host:port in font URL");
        return Err("Invalid font URL host".to_string());
    } else {
        authority
    };

    let host = host_raw.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        em624_driver::debug_log::log(
            "SEC_FONT",
            &format!("blocked internal/loopback font host: {host}"),
        );
        return Err(format!("Disallowed font host: {host}"));
    }

    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        if is_disallowed_ip(ip) {
            em624_driver::debug_log::log("SEC_FONT", &format!("blocked private/loopback IP: {ip}"));
            return Err("Disallowed private or loopback IP address".to_string());
        }
    }

    if let Some(allowed) = allowed_hosts {
        let trusted = allowed
            .iter()
            .any(|&h| host == h || host.ends_with(&format!(".{h}")));
        if !trusted {
            em624_driver::debug_log::log(
                "SEC_FONT",
                &format!("blocked untrusted CDN font host: {host}"),
            );
            return Err(format!("Untrusted font CDN host: {host}"));
        }
    }

    Ok(())
}

fn read_bounded_css(body: ureq::Body) -> Option<String> {
    let mut bytes = Vec::new();
    body.into_reader()
        .take((MAX_CSS_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_CSS_BYTES {
        em624_driver::debug_log::log(
            "SEC_FONT",
            &format!("rejected oversized stylesheet (> {MAX_CSS_BYTES} bytes)"),
        );
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn font_agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .max_redirects(3)
        .user_agent("curl/7.68.0")
        .build()
        .into()
}

fn fetch_google_fonts(name: &str) -> Result<(String, String, Vec<u8>), String> {
    let agent = font_agent(6);

    let mut candidates = vec![name.trim().to_string()];
    let title_cased = to_title_case(name.trim());
    if title_cased != name.trim() {
        candidates.push(title_cased);
    }

    for cand in candidates {
        let enc = url_encode(&cand);
        let urls = [
            format!("https://fonts.googleapis.com/css?family={enc}:400,700"),
            format!("https://fonts.googleapis.com/css?family={enc}"),
        ];

        for css_url in urls {
            let resp = match agent.get(&css_url).call() {
                Ok(r) => r,
                Err(_) => continue,
            };

            if resp.status() == 200 {
                if let Some(css_text) = read_bounded_css(resp.into_body()) {
                    if let Some(ttf_url) = extract_ttf_url(&css_text) {
                        if validate_remote_font_url(&ttf_url, Some(TRUSTED_FONT_HOSTS)).is_err() {
                            continue;
                        }
                        if let Ok(font_resp) = agent.get(&ttf_url).call() {
                            if font_resp.status() == 200 {
                                let mut bytes = Vec::new();
                                if font_resp
                                    .into_body()
                                    .into_reader()
                                    .take(10 * 1024 * 1024)
                                    .read_to_end(&mut bytes)
                                    .is_ok()
                                    && validate_font_data(&bytes).is_ok()
                                {
                                    return Ok((cand, ttf_url, bytes));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Err(format!(
        "Font '{}' not found on Google Fonts. Verify spelling or case.",
        name
    ))
}

fn fetch_fontshare(name: &str) -> Result<(String, String, Vec<u8>), String> {
    let agent = font_agent(6);

    let slug = to_kebab_case(name.trim());
    let css_url = format!("https://api.fontshare.com/v2/css?f[]={slug}@400,700");

    let resp = agent
        .get(&css_url)
        .call()
        .map_err(|e| format!("Fontshare connection error: {e}"))?;

    if resp.status() == 200 {
        if let Some(css_text) = read_bounded_css(resp.into_body()) {
            if let Some(mut ttf_url) = extract_ttf_url(&css_text) {
                if ttf_url.starts_with("//") {
                    ttf_url = format!("https:{ttf_url}");
                }
                if validate_remote_font_url(&ttf_url, Some(TRUSTED_FONT_HOSTS)).is_ok() {
                    if let Ok(font_resp) = agent.get(&ttf_url).call() {
                        if font_resp.status() == 200 {
                            let mut bytes = Vec::new();
                            if font_resp
                                .into_body()
                                .into_reader()
                                .take(10 * 1024 * 1024)
                                .read_to_end(&mut bytes)
                                .is_ok()
                                && validate_font_data(&bytes).is_ok()
                            {
                                return Ok((name.trim().to_string(), ttf_url, bytes));
                            }
                        }
                    }
                }
            }
        }
    }

    Err(format!(
        "Font '{}' not found on Fontshare repository.",
        name
    ))
}

pub fn fetch_direct_url(url: &str) -> Result<(String, String, Vec<u8>), String> {
    validate_remote_font_url(url, None)?;
    let agent = font_agent(8);

    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("Direct URL fetch error: {e}"))?;

    if resp.status() == 200 {
        let mut bytes = Vec::new();
        resp.into_body()
            .into_reader()
            .take(15 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;

        validate_font_data(&bytes)?;

        let filename = url.split('?').next().unwrap_or(url);
        let name = filename
            .rsplit('/')
            .next()
            .unwrap_or("CustomFont")
            .trim_end_matches(".ttf")
            .trim_end_matches(".otf");

        return Ok((name.to_string(), url.to_string(), bytes));
    }

    Err(format!("HTTP error {}", resp.status()))
}

pub fn verify_and_fetch_font(
    input: &str,
    source_opt: FontSourceOption,
) -> Result<VerifiedFont, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Font name cannot be blank. Please enter a valid font name.".to_string());
    }

    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let (name, url, bytes) = fetch_direct_url(trimmed)?;
        let size_kb = bytes.len() / 1024;
        return Ok(VerifiedFont {
            display_name: name.clone(),
            family_name: name,
            source_name: "Direct URL",
            download_url: url,
            font_bytes: bytes,
            file_size_kb: size_kb,
        });
    }

    match source_opt {
        FontSourceOption::GoogleFonts => {
            let (name, url, bytes) = fetch_google_fonts(trimmed)?;
            let size_kb = bytes.len() / 1024;
            Ok(VerifiedFont {
                display_name: name.clone(),
                family_name: name,
                source_name: "Google Fonts",
                download_url: url,
                font_bytes: bytes,
                file_size_kb: size_kb,
            })
        }
        FontSourceOption::Fontshare => {
            let (name, url, bytes) = fetch_fontshare(trimmed)?;
            let size_kb = bytes.len() / 1024;
            Ok(VerifiedFont {
                display_name: name.clone(),
                family_name: name,
                source_name: "Fontshare",
                download_url: url,
                font_bytes: bytes,
                file_size_kb: size_kb,
            })
        }
        FontSourceOption::Auto => {
            if let Ok((name, url, bytes)) = fetch_google_fonts(trimmed) {
                let size_kb = bytes.len() / 1024;
                return Ok(VerifiedFont {
                    display_name: name.clone(),
                    family_name: name,
                    source_name: "Google Fonts",
                    download_url: url,
                    font_bytes: bytes,
                    file_size_kb: size_kb,
                });
            }

            if let Ok((name, url, bytes)) = fetch_fontshare(trimmed) {
                let size_kb = bytes.len() / 1024;
                return Ok(VerifiedFont {
                    display_name: name.clone(),
                    family_name: name,
                    source_name: "Fontshare",
                    download_url: url,
                    font_bytes: bytes,
                    file_size_kb: size_kb,
                });
            }

            Err(format!(
                "Font '{}' was not found on Google Fonts or Fontshare. Verify spelling, try standard Title Case (e.g., 'Inter', 'General Sans'), or paste a direct TTF link.",
                trimmed
            ))
        }
    }
}

pub fn fetch_font_variants(
    input: &str,
    source_opt: FontSourceOption,
) -> Result<Vec<FontVariant>, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Font name cannot be blank".to_string());
    }

    let agent = font_agent(6);
    let mut variants = Vec::new();

    if source_opt == FontSourceOption::Auto || source_opt == FontSourceOption::GoogleFonts {
        let enc = url_encode(trimmed);
        let urls = [
            format!("https://fonts.googleapis.com/css?family={enc}:100,200,300,400,500,600,700,800,900,100i,200i,300i,400i,500i,600i,700i,800i,900i"),
            format!("https://fonts.googleapis.com/css?family={enc}:100,200,300,400,500,600,700,800,900"),
            format!("https://fonts.googleapis.com/css?family={enc}"),
        ];

        for css_url in urls {
            if let Ok(resp) = agent.get(&css_url).call() {
                if resp.status() == 200 {
                    if let Some(css) = read_bounded_css(resp.into_body()) {
                        parse_css_font_faces(&css, &mut variants);
                        if !variants.is_empty() {
                            break;
                        }
                    }
                }
            }
        }
    }

    if variants.is_empty()
        && (source_opt == FontSourceOption::Auto || source_opt == FontSourceOption::Fontshare)
    {
        let slug = to_kebab_case(trimmed);
        let css_url = format!(
            "https://api.fontshare.com/v2/css?f[]={slug}@100,200,300,400,500,600,700,800,900"
        );
        if let Ok(resp) = agent.get(&css_url).call() {
            if resp.status() == 200 {
                if let Some(css) = read_bounded_css(resp.into_body()) {
                    parse_css_font_faces(&css, &mut variants);
                }
            }
        }
    }

    if variants.is_empty() {
        return Err(format!("No variants found for font '{}'", trimmed));
    }

    variants.sort_by(|a, b| a.italic.cmp(&b.italic).then(a.weight.cmp(&b.weight)));
    variants.dedup_by(|a, b| a.weight == b.weight && a.italic == b.italic);

    Ok(variants)
}

fn parse_css_font_faces(css: &str, out: &mut Vec<FontVariant>) {
    for block in css.split("@font-face") {
        if block.trim().is_empty() {
            continue;
        }
        let weight = extract_font_weight(block).unwrap_or(400);
        let italic = block.contains("font-style: italic");
        if let Some(mut url) = extract_ttf_url(block) {
            if url.starts_with("//") {
                url = format!("https:{url}");
            }
            if validate_remote_font_url(&url, Some(TRUSTED_FONT_HOSTS)).is_err() {
                continue;
            }
            let label = format_variant_label(weight, italic);
            out.push(FontVariant {
                label,
                weight,
                italic,
                download_url: url,
            });
        }
    }
}

fn extract_font_weight(block: &str) -> Option<u16> {
    if let Some(pos) = block.find("font-weight:") {
        let after = &block[pos + 12..];
        let num_str: String = after
            .chars()
            .take_while(|c| c.is_whitespace() || c.is_ascii_digit())
            .filter(|c| c.is_ascii_digit())
            .collect();
        return num_str.parse().ok();
    }
    None
}

fn format_variant_label(weight: u16, italic: bool) -> String {
    let name = match weight {
        100 => "Thin",
        200 => "ExtraLight",
        300 => "Light",
        400 => "Regular",
        500 => "Medium",
        600 => "SemiBold",
        700 => "Bold",
        800 => "ExtraBold",
        900 => "Black",
        _ => "Custom",
    };
    if italic {
        format!("{name} {weight} Italic")
    } else {
        format!("{name} {weight}")
    }
}

pub fn start_fetch_font_variants(
    input: String,
    source_opt: FontSourceOption,
) -> Receiver<Result<Vec<FontVariant>, String>> {
    let (tx, rx) = channel();
    thread::spawn(move || {
        let res = fetch_font_variants(&input, source_opt);
        let _ = tx.send(res);
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_to_kebab_case() {
        assert_eq!(to_kebab_case("General Sans"), "general-sans");
        assert_eq!(to_kebab_case("Fira Code"), "fira-code");
        assert_eq!(to_kebab_case("Clash Display"), "clash-display");
        assert_eq!(to_kebab_case("Inter"), "inter");
    }

    #[test]
    fn test_validate_font_data() {
        let invalid = [0u8; 10];
        assert!(validate_font_data(&invalid).is_err());

        let mut ttf = vec![0x00, 0x01, 0x00, 0x00, 0x00, 0x05];
        ttf.extend_from_slice(&[0u8; 100]);
        assert!(validate_font_data(&ttf).is_ok());

        let mut otf = b"OTTO".to_vec();
        otf.extend_from_slice(&[0x00, 0x05]);
        otf.extend_from_slice(&[0u8; 100]);
        assert!(validate_font_data(&otf).is_ok());
    }

    #[test]
    fn test_font_source_display() {
        assert_eq!(
            FontSourceOption::Auto.display_name(),
            "Auto (Google + Fontshare)"
        );
        assert_eq!(
            FontSourceOption::GoogleFonts.display_name(),
            "Google Fonts (1500+ fonts)"
        );
        assert_eq!(
            FontSourceOption::Fontshare.display_name(),
            "Fontshare (Free Quality Fonts)"
        );
    }

    #[test]
    fn test_random_font_batch() {
        let mut shown = Vec::new();
        let batch1 = get_random_font_batch(10, &mut shown);
        assert_eq!(batch1.len(), 10);
        assert_eq!(shown.len(), 10);

        let batch2 = get_random_font_batch(10, &mut shown);
        assert_eq!(batch2.len(), 10);
        assert_eq!(shown.len(), 20);

        let set: std::collections::HashSet<_> = shown.iter().collect();
        assert_eq!(set.len(), 20);
    }

    #[test]
    fn validates_https_and_blocks_ssrf_font_urls() {
        assert!(validate_remote_font_url(
            "https://fonts.gstatic.com/s/inter/v18/font.ttf",
            Some(TRUSTED_FONT_HOSTS)
        )
        .is_ok());
        assert!(validate_remote_font_url("https://example.com/font.ttf", None).is_ok());
        assert!(validate_remote_font_url("http://fonts.gstatic.com/font.ttf", None).is_err());
        assert!(validate_remote_font_url("https://localhost/font.ttf", None).is_err());
        assert!(validate_remote_font_url("https://127.0.0.1:8080/font.ttf", None).is_err());
        assert!(validate_remote_font_url("https://169.254.169.254/latest", None).is_err());
        assert!(validate_remote_font_url("https://10.0.0.1/font.ttf", None).is_err());
        assert!(validate_remote_font_url("https://192.168.1.50/font.ttf", None).is_err());
        assert!(validate_remote_font_url(
            "https://evil.example/font.ttf",
            Some(TRUSTED_FONT_HOSTS)
        )
        .is_err());
    }
}
