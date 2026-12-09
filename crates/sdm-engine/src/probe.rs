use crate::types::EngineError;
use crate::util::{
    filename_from_content_disposition, filename_from_url, now_ms, parse_content_range_total,
};
use reqwest::header::{
    ACCEPT_ENCODING, ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE,
    CONTENT_TYPE, COOKIE, ETAG, LAST_MODIFIED, RANGE, REFERER, USER_AGENT,
};
use reqwest::{Client, RequestBuilder, Response};
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct RequestContext<'a> {
    pub user_agent: &'a str,
    pub cookie: Option<&'a str>,
    pub referer: Option<&'a str>,
}

pub fn apply_headers(builder: RequestBuilder, ctx: &RequestContext<'_>) -> RequestBuilder {
    let mut builder = builder
        .header(ACCEPT_ENCODING, "identity")
        .header(USER_AGENT, ctx.user_agent);
    if let Some(cookie) = ctx.cookie.filter(|c| !c.is_empty()) {
        builder = builder.header(COOKIE, cookie);
    }
    if let Some(referer) = ctx.referer.filter(|r| !r.is_empty()) {
        builder = builder.header(REFERER, referer);
    }
    builder
}

#[derive(Debug, Clone)]
pub struct ProbeOutcome {
    pub final_url: String,
    pub filename: String,
    pub total: Option<u64>,
    pub supports_range: bool,
    pub content_type: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

#[derive(Default)]
struct HeaderInfo {
    total: Option<u64>,
    supports_range: bool,
    filename: Option<String>,
    content_type: Option<String>,
    etag: Option<String>,
    last_modified: Option<String>,
    range_total: Option<u64>,
}

fn header_str(resp: &Response, name: reqwest::header::HeaderName) -> Option<String> {
    resp.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

fn inspect(resp: &Response) -> HeaderInfo {
    let total = header_str(resp, CONTENT_LENGTH).and_then(|v| v.trim().parse::<u64>().ok());
    let supports_range = header_str(resp, ACCEPT_RANGES)
        .map(|v| v.to_ascii_lowercase().contains("bytes"))
        .unwrap_or(false);
    let filename =
        header_str(resp, CONTENT_DISPOSITION).and_then(|v| filename_from_content_disposition(&v));
    let content_type = header_str(resp, CONTENT_TYPE);
    let etag = header_str(resp, ETAG);
    let last_modified = header_str(resp, LAST_MODIFIED);
    let range_total = header_str(resp, CONTENT_RANGE).and_then(|v| parse_content_range_total(&v));
    HeaderInfo {
        total,
        supports_range,
        filename,
        content_type,
        last_modified,
        etag,
        range_total,
    }
}

pub async fn probe(
    client: &Client,
    url: &str,
    ctx: &RequestContext<'_>,
) -> Result<ProbeOutcome, EngineError> {
    // 1) HEAD, when the server allows it.
    let head = apply_headers(client.head(url), ctx)
        .timeout(Duration::from_secs(20))
        .send()
        .await;
    let head_info = match head {
        Ok(resp) if resp.status().is_success() => Some(inspect(&resp)),
        _ => None,
    };

    // A complete HEAD answer avoids the 1-byte GET entirely.
    if let Some(info) = &head_info {
        if info.supports_range && info.total.is_some() {
            return Ok(ProbeOutcome {
                final_url: url.to_string(),
                filename: info
                    .filename
                    .clone()
                    .or_else(|| filename_from_url(url))
                    .unwrap_or_else(|| format!("download-{}.bin", now_ms())),
                total: info.total,
                supports_range: true,
                content_type: info.content_type.clone(),
                etag: info.etag.clone(),
                last_modified: info.last_modified.clone(),
            });
        }
    }

    // 2) Confirm with a 1-byte Range request.
    let resp = apply_headers(client.get(url), ctx)
        .header(RANGE, "bytes=0-0")
        .timeout(Duration::from_secs(25))
        .send()
        .await
        .map_err(|e| EngineError::Http(e.to_string()))?;

    let status = resp.status();
    let info = inspect(&resp);
    let (supports_range, total) = match status.as_u16() {
        // We asked for exactly one byte, so a 206 whose Content-Length is 1 tells us
        // nothing about the file size — only Content-Range carries the real total.
        // (ModelScope answers exactly like this, which used to yield a 1-byte "finished" file.)
        206 => (true, info.range_total),
        200 => (false, info.total),
        416 => (info.range_total.is_some(), info.range_total),
        _ if status.is_success() => (false, info.total),
        _ => {
            return Err(EngineError::Http(format!("probe returned HTTP {status}")));
        }
    };

    // Without a known size there is nothing to split.
    let supports_range = supports_range && total.is_some();

    let filename = info
        .filename
        .or_else(|| head_info.as_ref().and_then(|h| h.filename.clone()))
        .or_else(|| filename_from_url(resp.url().as_str()))
        .unwrap_or_else(|| format!("download-{}.bin", now_ms()));
    let content_type = info
        .content_type
        .or_else(|| head_info.as_ref().and_then(|h| h.content_type.clone()));
    let etag = info
        .etag
        .or_else(|| head_info.as_ref().and_then(|h| h.etag.clone()));
    let last_modified = info
        .last_modified
        .or_else(|| head_info.as_ref().and_then(|h| h.last_modified.clone()));

    Ok(ProbeOutcome {
        final_url: resp.url().to_string(),
        filename,
        total,
        supports_range,
        content_type,
        etag,
        last_modified,
    })
}
