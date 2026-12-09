use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorInfo {
    pub task_id: Option<String>,
    pub code: String,
    pub message: String,
    pub detail: Option<String>,
    pub http_status: Option<u16>,
    pub retryable: bool,
    pub actions: Vec<String>,
    pub icon: String,
}

fn status_from(raw: &str) -> Option<u16> {
    let idx = raw.find("HTTP ")?;
    let rest = &raw[idx + 5..];
    let token: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    token.parse().ok()
}

fn code_meta(code: &str) -> (String, String, bool, Vec<&'static str>) {
    let entry = match code {
        "NET_TIMEOUT" => (
            "连接超时，水流被截断",
            "WaveTimeout",
            true,
            vec!["retry", "close"],
        ),
        "NET_UNREACHABLE" => (
            "无法连接到服务器",
            "SignalLost",
            true,
            vec!["retry", "close"],
        ),
        "NET_TLS" => ("安全连接失败", "ShieldCrack", true, vec!["retry", "close"]),
        "NET_RESET" => ("连接被中断", "BrokenDrop", true, vec!["retry", "close"]),
        "HTTP_401" => ("需要登录或凭证已失效", "LockCurrent", false, vec!["close"]),
        "HTTP_403" => (
            "服务器拒绝访问",
            "LockCurrent",
            false,
            vec!["retry", "close"],
        ),
        "HTTP_404" => (
            "文件不存在（404）",
            "DropletBroken",
            false,
            vec!["retry", "close"],
        ),
        "HTTP_410" => ("文件已被移除（410）", "DropletBroken", false, vec!["close"]),
        "HTTP_416" => (
            "分段越界，需要重新探测",
            "RangeRipple",
            true,
            vec!["retry", "close"],
        ),
        "HTTP_429" => (
            "请求过于频繁，稍后重试",
            "HourglassRipple",
            true,
            vec!["retry", "close"],
        ),
        "HTTP_5XX" => (
            "服务器暂时不可用",
            "ValveClosed",
            true,
            vec!["retry", "close"],
        ),
        "DISK_FULL" => (
            "磁盘空间不足",
            "VesselOverflow",
            false,
            vec!["changePath", "close"],
        ),
        "DISK_PERMISSION" => (
            "没有写入权限",
            "FolderLocked",
            false,
            vec!["changePath", "close"],
        ),
        "DISK_IO" => (
            "写入文件失败",
            "VesselLeak",
            true,
            vec!["retry", "changePath", "close"],
        ),
        "PATH_INVALID" => (
            "保存路径无效",
            "SignpostBroken",
            false,
            vec!["changePath", "close"],
        ),
        "FILE_LOCKED" => (
            "文件正被其他程序占用",
            "LockCurrent",
            true,
            vec!["retry", "close"],
        ),
        "HASH_MISMATCH" => (
            "SHA-256 校验失败",
            "FingerprintCrack",
            true,
            vec!["retry", "openFolder", "close"],
        ),
        "HASH_FAILED" => (
            "无法完成校验",
            "FingerprintCrack",
            true,
            vec!["retry", "close"],
        ),
        "RANGE_UNSUPPORTED" => (
            "服务器不支持分段，已切换单线程",
            "SingleStream",
            false,
            vec!["close"],
        ),
        "MIRROR_MISMATCH" => (
            "镜像文件不一致，已改用单源",
            "MirrorSplit",
            false,
            vec!["close"],
        ),
        "ALL_SOURCES_FAILED" => (
            "所有下载源均不可用",
            "MirrorSplit",
            true,
            vec!["retry", "close"],
        ),
        "CATEGORY_MOVE_FAILED" => (
            "自动归档失败，文件仍在原目录",
            "FolderLocked",
            true,
            vec!["retryArchive", "close"],
        ),
        "SCHEDULE_INVALID" => ("计划时间段无效", "HourglassRipple", false, vec!["close"]),
        "CLIPBOARD_UNAVAILABLE" => ("无法读取剪贴板", "BrokenDrop", false, vec!["close"]),
        "PARTS_MISSING" => (
            "临时分片缺失，需要重新下载",
            "VesselLeak",
            true,
            vec!["retry", "close"],
        ),
        "TASK_NOT_FOUND" => ("任务不存在", "GenericWarning", false, vec!["close"]),
        "INVALID_URL" => ("链接无效", "SignpostBroken", false, vec!["close"]),
        "INVALID_THREADS" => ("线程数必须在 1–32", "GenericWarning", false, vec!["close"]),
        _ => (
            "发生未知错误",
            "RippleQuestion",
            true,
            vec!["retry", "details", "close"],
        ),
    };
    (entry.0.to_string(), entry.1.to_string(), entry.2, entry.3)
}

pub fn make(code: &str, task_id: Option<String>, detail: impl Into<String>) -> ErrorInfo {
    let detail = detail.into();
    let (message, icon, retryable, actions) = code_meta(code);
    ErrorInfo {
        task_id,
        code: code.to_string(),
        message,
        detail: if detail.is_empty() {
            None
        } else {
            Some(detail)
        },
        http_status: None,
        retryable,
        actions: actions.into_iter().map(|s| s.to_string()).collect(),
        icon,
    }
}

/// Turn the engine's human-readable failure into a structured, actionable error.
pub fn classify(task_id: Option<String>, raw: &str) -> ErrorInfo {
    let raw = raw.trim();
    let lower = raw.to_ascii_lowercase();
    let http = status_from(raw);

    let code = if let Some(status) = http {
        match status {
            401 => "HTTP_401",
            403 => "HTTP_403",
            404 => "HTTP_404",
            410 => "HTTP_410",
            416 => "HTTP_416",
            429 => "HTTP_429",
            400..=499 => "HTTP_4XX",
            _ => "HTTP_5XX",
        }
    } else if lower.contains("sha-256") || lower.contains("hash mismatch") {
        "HASH_MISMATCH"
    } else if lower.contains("os error 112")
        || lower.contains("disk full")
        || lower.contains("no space")
        || lower.contains("空间不足")
    {
        "DISK_FULL"
    } else if lower.contains("os error 5")
        || lower.contains("access is denied")
        || lower.contains("permission denied")
    {
        "DISK_PERMISSION"
    } else if lower.contains("os error 32") || lower.contains("being used") {
        "FILE_LOCKED"
    } else if lower.contains("timeout") || lower.contains("timed out") {
        "NET_TIMEOUT"
    } else if lower.contains("certificate")
        || lower.contains("tls")
        || lower.contains("ssl")
        || lower.contains("handshake")
    {
        "NET_TLS"
    } else if lower.contains("dns")
        || lower.contains("lookup")
        || lower.contains("connect")
        || lower.contains("unreachable")
        || lower.contains("refused")
    {
        "NET_UNREACHABLE"
    } else if lower.contains("reset")
        || lower.contains("closed")
        || lower.contains("stream interrupted")
        || lower.contains("connection")
    {
        "NET_RESET"
    } else if lower.contains("parts are incomplete") || lower.contains("temporary parts") {
        "PARTS_MISSING"
    } else if lower.contains("all sources failed") {
        "ALL_SOURCES_FAILED"
    } else if lower.contains("mirror") {
        "MIRROR_MISMATCH"
    } else if lower.contains("invalid url") {
        "INVALID_URL"
    } else if lower.contains("task not found") {
        "TASK_NOT_FOUND"
    } else if lower.contains("threads must") {
        "INVALID_THREADS"
    } else if lower.contains("write failed")
        || lower.contains("flush")
        || lower.contains("create part dir")
        || lower.contains("rename")
        || lower.contains("temp file")
    {
        "DISK_IO"
    } else {
        "UNKNOWN"
    };

    let mut info = make(code, task_id, raw);
    info.http_status = http;
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_http_and_disk() {
        assert_eq!(classify(None, "HTTP 404 Not Found").code, "HTTP_404");
        assert_eq!(
            classify(None, "probe returned HTTP 403 Forbidden").code,
            "HTTP_403"
        );
        assert_eq!(
            classify(None, "write failed: The disk is full. (os error 112)").code,
            "DISK_FULL"
        );
        assert_eq!(classify(None, "SHA-256 校验失败").code, "HASH_MISMATCH");
        assert_eq!(
            classify(None, "request failed: timed out").code,
            "NET_TIMEOUT"
        );
    }
}
