// Rust | crates/ultikey-gui/src/updater.rs | Zero-dependency Windows WinHTTP GitHub Releases update checker

use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetTimeouts,
};
use windows_core::PCWSTR;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub html_url: String,
    pub is_newer: bool,
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Validate a GitHub `owner/repo` slug cleanly to prevent path injection.
pub fn normalize_repo_slug(raw: &str) -> Option<String> {
    let trimmed = raw
        .trim()
        .trim_start_matches("https://github.com/")
        .trim_start_matches("http://github.com/")
        .trim_end_matches('/')
        .trim_end_matches(".git");
    let mut parts = trimmed.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    if parts.next().is_some() || owner.is_empty() || repo.is_empty() {
        return None;
    }
    let valid_part = |p: &str| {
        p != "."
            && p != ".."
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if valid_part(owner) && valid_part(repo) {
        Some(format!("{owner}/{repo}"))
    } else {
        None
    }
}

fn parse_semver_tuple(v: &str) -> Option<(u64, u64, u64, bool)> {
    let cleaned = v.trim().trim_start_matches(['v', 'V']);
    let without_build = cleaned.split('+').next().unwrap_or(cleaned);
    let (core, is_stable) = match without_build.split_once('-') {
        Some((c, _pre)) => (c, false),
        None => (without_build, true),
    };
    let mut it = core.split('.');
    let major = it.next()?.parse::<u64>().ok()?;
    let minor = it.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = it.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch, is_stable))
}

pub fn is_newer_version(current: &str, latest_tag: &str) -> bool {
    match (parse_semver_tuple(current), parse_semver_tuple(latest_tag)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub fn parse_github_release_json(body: &str, current_version: &str) -> Result<ReleaseInfo, String> {
    let val: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("Phản hồi GitHub không hợp lệ: {e}"))?;
    let tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Chưa có bản phát hành (Release) nào trên GitHub".to_string())?
        .to_string();
    let html_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("https://github.com/"))
        .unwrap_or("https://github.com/")
        .to_string();
    let is_newer = is_newer_version(current_version, &tag);
    Ok(ReleaseInfo {
        tag,
        html_url,
        is_newer,
    })
}

/// Query `https://api.github.com/repos/<owner>/<repo>/releases/latest` using native WinHTTP.
pub fn check_latest_release(repo_input: &str) -> Result<ReleaseInfo, String> {
    let slug = normalize_repo_slug(repo_input).ok_or_else(|| {
        "Nhập đúng định dạng GitHub repo: owner/UltiKey (vd: myuser/UltiKey)".to_string()
    })?;
    let path = format!("/repos/{slug}/releases/latest");
    let ua_w = to_wide_null(&format!("UltiKey/{CURRENT_VERSION}"));
    let host_w = to_wide_null("api.github.com");
    let method_w = to_wide_null("GET");
    let path_w = to_wide_null(&path);
    let headers_w = to_wide_null("Accept: application/vnd.github+json\r\n");

    unsafe {
        let session = WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("Không khởi tạo được WinHTTP".to_string());
        }
        let _ = WinHttpSetTimeouts(session, 5000, 6000, 6000, 8000);

        let result = (|| -> Result<ReleaseInfo, String> {
            let connect = WinHttpConnect(session, PCWSTR(host_w.as_ptr()), 443, 0);
            if connect.is_null() {
                return Err("Không kết nối được tới api.github.com".to_string());
            }

            let req_res = (|| -> Result<ReleaseInfo, String> {
                let request = WinHttpOpenRequest(
                    connect,
                    PCWSTR(method_w.as_ptr()),
                    PCWSTR(path_w.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    std::ptr::null(),
                    WINHTTP_FLAG_SECURE,
                );
                if request.is_null() {
                    return Err("Không tạo được yêu cầu HTTPS tới GitHub".to_string());
                }

                let inner = (|| -> Result<ReleaseInfo, String> {
                    let _ = WinHttpAddRequestHeaders(
                        request,
                        &headers_w[..headers_w.len() - 1],
                        WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
                    );
                    WinHttpSendRequest(request, None, None, 0, 0, 0)
                        .map_err(|_| "Không gửi được yêu cầu kiểm tra cập nhật (kiểm tra kết nối mạng)".to_string())?;
                    WinHttpReceiveResponse(request, std::ptr::null_mut())
                        .map_err(|_| "Không nhận được phản hồi từ GitHub".to_string())?;

                    let mut status_code: u32 = 0;
                    let mut status_len = std::mem::size_of::<u32>() as u32;
                    let _ = WinHttpQueryHeaders(
                        request,
                        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                        PCWSTR::null(),
                        Some((&mut status_code as *mut u32).cast()),
                        &mut status_len,
                        std::ptr::null_mut(),
                    );
                    if status_code == 404 {
                        return Err(format!("Không tìm thấy bản Release nào tại github.com/{slug}"));
                    }
                    if status_code != 200 {
                        return Err(format!("GitHub API trả về mã HTTP {status_code}"));
                    }

                    const MAX_BODY_BYTES: usize = 512 * 1024;
                    let mut body = Vec::new();
                    loop {
                        let mut avail: u32 = 0;
                        if WinHttpQueryDataAvailable(request, &mut avail).is_err() || avail == 0 {
                            break;
                        }
                        let remaining = MAX_BODY_BYTES.saturating_sub(body.len());
                        if remaining == 0 {
                            return Err("Phản hồi GitHub Release quá lớn (>512 KB)".to_string());
                        }
                        let to_read = (avail as usize).min(remaining);
                        let mut chunk = vec![0u8; to_read];
                        let mut read: u32 = 0;
                        if WinHttpReadData(
                            request,
                            chunk.as_mut_ptr().cast(),
                            to_read as u32,
                            &mut read,
                        )
                        .is_err()
                            || read == 0
                        {
                            break;
                        }
                        body.extend_from_slice(&chunk[..read as usize]);
                    }

                    let body_str = String::from_utf8_lossy(&body);
                    parse_github_release_json(&body_str, CURRENT_VERSION)
                })();

                let _ = WinHttpCloseHandle(request);
                inner
            })();

            let _ = WinHttpCloseHandle(connect);
            req_res
        })();

        let _ = WinHttpCloseHandle(session);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_multidigit() {
        assert!(is_newer_version("0.2.0", "v0.2.1"));
        assert!(is_newer_version("0.2.0", "v0.10.0"));
        assert!(is_newer_version("0.2.0", "1.0.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("0.2.0", "invalid"));
        // Prerelease < stable for identical major.minor.patch
        assert!(is_newer_version("0.2.0-beta.1", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0-rc1"));
    }

    #[test]
    fn repo_slug_normalization_rejects_malicious_paths() {
        assert_eq!(normalize_repo_slug("user/UltiKey").as_deref(), Some("user/UltiKey"));
        assert_eq!(
            normalize_repo_slug("https://github.com/user/UltiKey.git/").as_deref(),
            Some("user/UltiKey")
        );
        assert_eq!(normalize_repo_slug(""), None);
        assert_eq!(normalize_repo_slug("onlyowner"), None);
        assert_eq!(normalize_repo_slug("a/b/c"), None);
        assert_eq!(normalize_repo_slug("a/b?foo=1"), None);
        assert_eq!(normalize_repo_slug("./UltiKey"), None);
        assert_eq!(normalize_repo_slug("user/.."), None);
        assert_eq!(normalize_repo_slug("../.."), None);
    }

    #[test]
    fn github_release_json_parser_extracts_tag_and_url() {
        let json = r#"{"tag_name":"v0.3.0","html_url":"https://github.com/demo/UltiKey/releases/tag/v0.3.0"}"#;
        let info = parse_github_release_json(json, "0.2.0").expect("must parse");
        assert_eq!(info.tag, "v0.3.0");
        assert!(info.is_newer);
        assert_eq!(info.html_url, "https://github.com/demo/UltiKey/releases/tag/v0.3.0");
    }
}
