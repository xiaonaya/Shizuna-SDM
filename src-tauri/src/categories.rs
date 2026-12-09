use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRule {
    pub id: String,
    pub name: String,
    pub extensions: Vec<String>,
    pub target: String,
    pub color: String,
    pub priority: i32,
    pub enabled: bool,
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryStore {
    pub schema_version: u32,
    pub rules: Vec<CategoryRule>,
}

impl Default for CategoryStore {
    fn default() -> Self {
        Self {
            schema_version: 1,
            rules: default_rules(),
        }
    }
}

fn rule(
    id: &str,
    name: &str,
    extensions: &[&str],
    target: &str,
    color: &str,
    priority: i32,
) -> CategoryRule {
    CategoryRule {
        id: id.to_string(),
        name: name.to_string(),
        extensions: extensions.iter().map(|ext| ext.to_string()).collect(),
        target: target.to_string(),
        color: color.to_string(),
        priority,
        enabled: true,
        builtin: true,
    }
}

fn default_rules() -> Vec<CategoryRule> {
    vec![
        rule(
            "installers",
            "安装包",
            &["exe", "msi", "msix", "apk", "dmg", "pkg", "deb", "rpm"],
            "安装包",
            "#FFB86B",
            10,
        ),
        rule(
            "archives",
            "压缩包",
            &["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "zst"],
            "压缩包",
            "#FFC46B",
            20,
        ),
        rule(
            "video",
            "视频",
            &["mp4", "mkv", "avi", "mov", "webm", "flv", "wmv"],
            "视频",
            "#8B7CF6",
            30,
        ),
        rule(
            "audio",
            "音频",
            &["mp3", "flac", "wav", "aac", "m4a", "ogg", "opus"],
            "音频",
            "#7C8DEF",
            40,
        ),
        rule(
            "documents",
            "文档",
            &[
                "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "md", "epub",
            ],
            "文档",
            "#7ED9A4",
            50,
        ),
        rule(
            "images",
            "图片",
            &["jpg", "jpeg", "png", "gif", "webp", "svg", "bmp", "tiff"],
            "图片",
            "#6FD8CF",
            60,
        ),
        rule(
            "code",
            "代码",
            &[
                "js", "ts", "tsx", "rs", "py", "json", "html", "css", "go", "java",
            ],
            "代码",
            "#A9C7E8",
            70,
        ),
    ]
}

fn normalize_ext(ext: &str) -> String {
    ext.trim().trim_start_matches('.').to_ascii_lowercase()
}

impl CategoryRule {
    pub fn matches(&self, filename: &str) -> bool {
        let ext = Path::new(filename)
            .extension()
            .and_then(|ext| ext.to_str())
            .map(normalize_ext)
            .unwrap_or_default();
        !ext.is_empty()
            && self
                .extensions
                .iter()
                .any(|item| normalize_ext(item) == ext)
    }

    pub fn target_path(&self, base_dir: &Path) -> Option<PathBuf> {
        let target = Path::new(&self.target);
        if target.is_absolute() {
            if target
                .components()
                .any(|c| matches!(c, Component::ParentDir))
            {
                return None;
            }
            return Some(target.to_path_buf());
        }
        if target.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return None;
        }
        Some(base_dir.join(target))
    }
}

impl CategoryStore {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("categories.json");
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join("categories.json");
        let tmp = dir.join("categories.json.tmp");
        let body = serde_json::to_string_pretty(self)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::Other, err))?;
        fs::write(&tmp, body)?;
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp, &path)
    }

    pub fn classify(&self, filename: &str) -> Option<CategoryRule> {
        let mut rules: Vec<&CategoryRule> = self.rules.iter().filter(|rule| rule.enabled).collect();
        rules.sort_by_key(|rule| rule.priority);
        rules
            .into_iter()
            .find(|rule| rule.matches(filename))
            .cloned()
    }

    pub fn preview(&self, filename: &str, base_dir: &Path) -> Option<(CategoryRule, PathBuf)> {
        let rule = self.classify(filename)?;
        let target = rule.target_path(base_dir)?;
        Some((rule, target))
    }
}

/// Move a completed file into its category folder. Same-volume rename first,
/// then copy+delete for cross-volume moves.
pub fn archive_file(rule: &CategoryRule, file: &Path, base_dir: &Path) -> Result<PathBuf, String> {
    let dir = rule
        .target_path(base_dir)
        .ok_or_else(|| "invalid category target".to_string())?;
    fs::create_dir_all(&dir).map_err(|err| format!("create category dir: {err}"))?;
    let filename = file
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .ok_or_else(|| "missing filename".to_string())?;
    let dest = sdm_engine::util::unique_path(&dir, &filename);
    if file == dest {
        return Ok(dest);
    }
    match fs::rename(file, &dest) {
        Ok(()) => Ok(dest),
        Err(_) => {
            fs::copy(file, &dest).map_err(|err| format!("copy to category: {err}"))?;
            fs::remove_file(file).map_err(|err| format!("remove original: {err}"))?;
            Ok(dest)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_archives_and_rejects_traversal() {
        let store = CategoryStore::default();
        let rule = store.classify("a.ZIP").unwrap();
        assert_eq!(rule.name, "压缩包");
        let bad = CategoryRule {
            target: "../escape".into(),
            ..rule
        };
        assert!(bad.target_path(Path::new("C:/base")).is_none());
    }
}
