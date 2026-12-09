use serde_json::json;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Default)]
struct Args {
    url: Option<String>,
    threads: Option<u8>,
    out_dir: Option<String>,
    filename: Option<String>,
    sha256: Option<String>,
    mirrors: Vec<String>,
    port: Option<u16>,
    secret: Option<String>,
    json: bool,
    help: bool,
}

fn print_help() {
    println!(
        r#"sdm-cli — Shizuna Download Manager command line

Usage:
  sdm-cli <http-url> [options]

Options:
  -t, --threads <1-32>      connections for this task (default from SDM settings)
  -o, --out <dir>           save directory (must exist or be creatable)
  -n, --name <filename>     suggested filename
      --sha256 <hex>        expected SHA-256 (64 hex chars)
      --mirror <url>        add a mirror (repeatable)
      --port <port>         override bridge port
      --secret <secret>     override bridge secret
      --json                machine-readable output
  -h, --help                show this help

The command talks to an already running SDM over http://127.0.0.1:<port>.
Exit codes: 0 accepted, 2 bridge unavailable, 3 bad secret, 4 bad arguments."#
    );
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut iter = env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => args.help = true,
            "-t" | "--threads" => {
                let value = iter.next().ok_or("--threads 需要一个值")?;
                let threads: u8 = value.parse().map_err(|_| "--threads 必须是 1-32")?;
                if !(1..=32).contains(&threads) {
                    return Err("--threads 必须在 1-32".into());
                }
                args.threads = Some(threads);
            }
            "-o" | "--out" => {
                args.out_dir = Some(iter.next().ok_or("--out 需要一个目录")?);
            }
            "-n" | "--name" => {
                args.filename = Some(iter.next().ok_or("--name 需要一个文件名")?);
            }
            "--sha256" => {
                let value = iter.next().ok_or("--sha256 需要一个值")?;
                if !value.chars().all(|c| c.is_ascii_hexdigit()) || value.len() != 64 {
                    return Err("--sha256 必须是 64 位十六进制".into());
                }
                args.sha256 = Some(value);
            }
            "--mirror" => {
                args.mirrors
                    .push(iter.next().ok_or("--mirror 需要一个 URL")?);
            }
            "--port" => {
                args.port = Some(
                    iter.next()
                        .ok_or("--port 需要一个值")?
                        .parse()
                        .map_err(|_| "--port 无效")?,
                );
            }
            "--secret" => {
                args.secret = Some(iter.next().ok_or("--secret 需要一个值")?);
            }
            "--json" => args.json = true,
            other if other.starts_with("http://") || other.starts_with("https://") => {
                if args.url.is_some() {
                    return Err("一次只能投递一个主 URL；镜像请用 --mirror".into());
                }
                args.url = Some(other.to_string());
            }
            other => return Err(format!("未知参数：{other}")),
        }
    }
    Ok(args)
}

fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("dev.shizuna.sdm").join("settings.json"))
}

fn read_settings() -> (Option<u16>, Option<String>) {
    let Some(path) = settings_path() else {
        return (None, None);
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return (None, None);
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return (None, None);
    };
    let port = value
        .get("bridgePort")
        .and_then(|v| v.as_u64())
        .and_then(|v| u16::try_from(v).ok());
    let secret = value
        .get("bridgeSecret")
        .and_then(|v| v.as_str())
        .map(|v| v.to_string());
    (port, secret)
}

fn post(port: u16, secret: &str, body: &str) -> Result<(u16, String), String> {
    let mut stream = TcpStream::connect_timeout(
        &format!("127.0.0.1:{port}")
            .parse()
            .map_err(|_| "invalid loopback address".to_string())?,
        Duration::from_secs(2),
    )
    .map_err(|err| format!("无法连接 127.0.0.1:{port}（SDM 未运行？）：{err}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
    let request = format!(
        "POST /v1/enqueue HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nX-SDM-Secret: {secret}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|err| format!("发送请求失败：{err}"))?;
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|err| format!("读取响应失败：{err}"))?;
    let status = response
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| "无法解析本地桥响应".to_string())?;
    let body = response
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or("")
        .trim()
        .to_string();
    Ok((status, body))
}

fn main() {
    let args = match parse_args() {
        Ok(args) => args,
        Err(err) => {
            eprintln!("sdm-cli: {err}");
            std::process::exit(4);
        }
    };
    if args.help {
        print_help();
        return;
    }
    let Some(url) = args.url else {
        print_help();
        std::process::exit(4);
    };

    let (default_port, default_secret) = read_settings();
    let port = args.port.or(default_port).unwrap_or(7845);
    let secret = args.secret.or(default_secret).unwrap_or_default();
    if secret.is_empty() {
        eprintln!("sdm-cli: 未找到 bridge secret，请在 SDM 设置页查看或传入 --secret");
        std::process::exit(4);
    }

    let mut payload = serde_json::Map::new();
    payload.insert("url".into(), json!(url));
    if let Some(threads) = args.threads {
        payload.insert("threads".into(), json!(threads));
    }
    if let Some(dir) = args.out_dir {
        payload.insert("saveDir".into(), json!(dir));
    }
    if let Some(name) = args.filename {
        payload.insert("filename".into(), json!(name));
    }
    if let Some(hash) = args.sha256 {
        payload.insert("expectedSha256".into(), json!(hash));
    }
    if !args.mirrors.is_empty() {
        payload.insert("mirrors".into(), json!(args.mirrors));
    }
    let body = serde_json::Value::Object(payload).to_string();

    match post(port, &secret, &body) {
        Ok((202, body)) => {
            if args.json {
                println!("{body}");
            } else if let Ok(value) = serde_json::from_str::<serde_json::Value>(&body) {
                println!(
                    "已加入队列：{}",
                    value.get("id").and_then(|v| v.as_str()).unwrap_or("?")
                );
            } else {
                println!("已加入队列");
            }
        }
        Ok((401, _)) => {
            eprintln!("sdm-cli: Secret 不正确");
            std::process::exit(3);
        }
        Ok((400, body)) => {
            eprintln!("sdm-cli: 参数被拒绝：{body}");
            std::process::exit(4);
        }
        Ok((status, body)) => {
            eprintln!("sdm-cli: 桥接返回 HTTP {status}：{body}");
            std::process::exit(4);
        }
        Err(err) => {
            eprintln!("sdm-cli: {err}");
            std::process::exit(2);
        }
    }
}
