use crate::types::{
    source_language_label, target_language_label, CompatibleConfig, GlossaryTerm, Languages,
    OllamaConfig,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use url::Url;

pub const INDEX_MODEL: &str = "hf.co/IndexTeam/Index-Translate-2B-GGUF:Q4_K_M";
pub const LOCAL_OLLAMA_URL: &str = "http://127.0.0.1:11434";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AsrConfig {
    pub model_path: String,
    pub device: String,
    #[serde(default)]
    pub gpu_library_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranslationConfig {
    pub provider: String,
    pub compatible: CompatibleConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub ollama: OllamaConfig,
    pub asr: AsrConfig,
    pub languages: Languages,
    pub translation: TranslationConfig,
    #[serde(default)]
    pub glossary: Vec<GlossaryTerm>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            ollama: OllamaConfig {
                base_url: LOCAL_OLLAMA_URL.to_string(),
                model: INDEX_MODEL.to_string(),
                timeout_ms: 15000,
                keep_alive: "5m".to_string(),
            },
            asr: AsrConfig {
                model_path: "models/whisper-large-v3-turbo".to_string(),
                device: "cuda".to_string(),
                gpu_library_path: String::new(),
            },
            languages: Languages::default(),
            translation: TranslationConfig {
                provider: "ollama".to_string(),
                compatible: CompatibleConfig {
                    base_url: "https://your-service.example/v1".to_string(),
                    model: String::new(),
                    timeout_ms: 15000,
                },
            },
            glossary: Vec::new(),
        }
    }
}

pub fn sanitize_glossary(terms: Vec<GlossaryTerm>) -> Result<Vec<GlossaryTerm>, String> {
    if terms.len() > 200 {
        return Err("术语表最多支持 200 条词条".to_string());
    }
    let mut out = Vec::new();
    for t in terms {
        let src = t.source.trim().to_string();
        let tgt = t.target.trim().to_string();
        if src.is_empty() || tgt.is_empty() {
            continue;
        }
        if src.len() > 100 || tgt.len() > 100 {
            return Err("单条术语长度不能超过 100 字符".to_string());
        }
        if !out.iter().any(|existing: &GlossaryTerm| existing.source == src) {
            out.push(GlossaryTerm {
                source: src,
                target: tgt,
            });
        }
    }
    Ok(out)
}

pub fn parse_languages(value: &Value) -> Result<Languages, String> {
    let source = value
        .get("source")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "请选择支持的源语言和目标语言".to_string())?;
    let target = value
        .get("target")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "请选择支持的源语言和目标语言".to_string())?;
    if source_language_label(source).is_none() || target_language_label(target).is_none() {
        return Err("请选择支持的源语言和目标语言".to_string());
    }
    Ok(Languages {
        source: source.to_string(),
        target: target.to_string(),
    })
}

pub fn is_local_url(base_url: &str) -> bool {
    Url::parse(base_url)
        .ok()
        .and_then(|u| u.host_str().map(|h| matches!(h, "127.0.0.1" | "localhost" | "[::1]" | "::1")))
        .unwrap_or(false)
}

fn valid_keep_alive(s: &str) -> bool {
    if s == "-1" || s == "0" {
        return true;
    }
    if s.len() < 2 {
        return false;
    }
    let (num, unit) = s.split_at(s.len() - 1);
    if !matches!(unit, "s" | "m" | "h") {
        return false;
    }
    let mut dot = false;
    !num.is_empty()
        && num.chars().all(|c| {
            if c == '.' {
                if dot {
                    false
                } else {
                    dot = true;
                    true
                }
            } else {
                c.is_ascii_digit()
            }
        })
        && !num.starts_with('.')
        && !num.ends_with('.')
}

fn parse_compatible(value: &Value, required: bool) -> Result<CompatibleConfig, String> {
    let base_url = value
        .get("baseUrl")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "请填写兼容 API 的地址和模型".to_string())?;
    let model = value
        .get("model")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "请填写兼容 API 的地址和模型".to_string())?;
    let url = Url::parse(base_url).map_err(|_| "在线 API 必须使用 HTTPS；本机测试可使用 HTTP".to_string())?;
    let scheme = url.scheme();
    if !matches!(scheme, "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || (scheme == "http" && !is_local_url(url.as_str()))
    {
        return Err("在线 API 必须使用 HTTPS；本机测试可使用 HTTP".to_string());
    }
    let timeout_ms = match value.get("timeoutMs") {
        None | Some(Value::Null) => 15000,
        Some(v) => v
            .as_u64()
            .filter(|t| *t >= 1000 && *t <= 120000)
            .ok_or_else(|| "timeoutMs 范围为 1000–120000".to_string())?,
    };
    if model.len() > 200 || (required && model.trim().is_empty()) {
        return Err("请填写在线服务模型名称".to_string());
    }
    Ok(CompatibleConfig {
        base_url: base_url.trim_end_matches('/').to_string(),
        model: model.trim().to_string(),
        timeout_ms,
    })
}

pub fn parse_config(value: &Value) -> Result<Config, String> {
    if !value.is_object() {
        return Err("配置必须是 JSON 对象".to_string());
    }
    let ollama = value
        .get("ollama")
        .ok_or_else(|| "配置缺少 ollama 或 asr".to_string())?;
    let asr = value
        .get("asr")
        .ok_or_else(|| "配置缺少 ollama 或 asr".to_string())?;

    let ollama_url_str = ollama
        .get("baseUrl")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Ollama 地址必须是 HTTP/HTTPS 服务地址".to_string())?;
    let u = Url::parse(ollama_url_str)
        .map_err(|_| "Ollama 地址必须是 HTTP/HTTPS 服务地址".to_string())?;
    if !matches!(u.scheme(), "http" | "https")
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err("Ollama 地址必须是 HTTP/HTTPS 服务地址".to_string());
    }

    let ollama_model = ollama
        .get("model")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 200)
        .ok_or_else(|| "请填写 Ollama 模型名称".to_string())?;

    let timeout = match ollama.get("timeoutMs") {
        None | Some(Value::Null) => 15000,
        Some(v) => v
            .as_u64()
            .filter(|t| *t >= 1000 && *t <= 120000)
            .ok_or_else(|| "timeoutMs 范围为 1000–120000".to_string())?,
    };

    let device = asr
        .get("device")
        .and_then(|v| v.as_str())
        .filter(|d| matches!(*d, "cuda" | "cpu"))
        .ok_or_else(|| "asr.device 必须为 cuda 或 cpu".to_string())?;

    let model_path = asr
        .get("modelPath")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "请配置语音识别模型目录".to_string())?;

    let gpu_library_path = match asr.get("gpuLibraryPath") {
        None | Some(Value::Null) => String::new(),
        Some(v) => v
            .as_str()
            .ok_or_else(|| "gpuLibraryPath 必须是目录字符串".to_string())?
            .to_string(),
    };

    let keep_alive = match ollama.get("keepAlive") {
        None | Some(Value::Null) => "5m".to_string(),
        Some(v) => {
            let s = v
                .as_str()
                .ok_or_else(|| "keepAlive 示例：5m、0 或 -1".to_string())?;
            if !valid_keep_alive(s) {
                return Err("keepAlive 示例：5m、0 或 -1".to_string());
            }
            s.to_string()
        }
    };

    let default_cfg = Config::default();
    let provider = value
        .get("translation")
        .and_then(|t| t.get("provider"))
        .and_then(|p| p.as_str())
        .unwrap_or("ollama");
    if !matches!(provider, "ollama" | "compatible") {
        return Err("无效的翻译服务类型".to_string());
    }

    let languages = match value.get("languages") {
        Some(v) => parse_languages(v)?,
        None => default_cfg.languages.clone(),
    };

    let compatible = match value.get("translation").and_then(|t| t.get("compatible")) {
        Some(v) => parse_compatible(v, provider == "compatible")?,
        None => parse_compatible(
            &serde_json::to_value(&default_cfg.translation.compatible).unwrap(),
            provider == "compatible",
        )?,
    };

    let glossary = match value.get("glossary") {
        Some(v) => {
            let parsed: Vec<GlossaryTerm> = serde_json::from_value(v.clone())
                .map_err(|_| "术语表格式无效".to_string())?;
            sanitize_glossary(parsed)?
        }
        None => Vec::new(),
    };

    Ok(Config {
        ollama: OllamaConfig {
            base_url: ollama_url_str.trim_end_matches('/').to_string(),
            model: ollama_model.to_string(),
            timeout_ms: timeout,
            keep_alive,
        },
        asr: AsrConfig {
            model_path: model_path.to_string(),
            device: device.to_string(),
            gpu_library_path,
        },
        languages,
        translation: TranslationConfig {
            provider: provider.to_string(),
            compatible,
        },
        glossary,
    })
}

pub fn read_config(file: &Path) -> Result<Config, String> {
    let raw = fs::read_to_string(file).map_err(|e| format!("读取配置文件失败：{e}"))?;
    let trimmed = raw.trim_start_matches('\u{feff}');
    let value: Value = serde_json::from_str(trimmed).map_err(|e| format!("配置文件 JSON 无效：{e}"))?;
    parse_config(&value)
}

pub fn save_json<T: Serialize>(file: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let tmp = PathBuf::from(format!("{}.tmp", file.display()));
    let mut content = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    content.push('\n');
    fs::write(&tmp, content).map_err(|e| format!("写入文件失败：{e}"))?;
    fs::rename(&tmp, file).map_err(|e| format!("保存文件失败：{e}"))?;
    Ok(())
}

pub fn model_directory(config_file: &Path, config: &Config) -> PathBuf {
    let mp = Path::new(&config.asr.model_path);
    if mp.is_absolute() {
        mp.to_path_buf()
    } else {
        config_file
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(mp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn accepts_local_config_and_normalizes_slashes() {
        let cfg = parse_config(&json!({
            "ollama": { "baseUrl": "http://127.0.0.1:11434///", "model": "qwen2.5:3b" },
            "asr": { "modelPath": "models/whisper", "device": "cuda" }
        }))
        .unwrap();
        assert_eq!(cfg.ollama.base_url, "http://127.0.0.1:11434");
        assert_eq!(cfg.ollama.keep_alive, "5m");
        assert_eq!(cfg.translation.provider, "ollama");
    }

    #[test]
    fn rejects_remote_http_compatible_api() {
        let res = parse_config(&json!({
            "ollama": { "baseUrl": "http://127.0.0.1:11434", "model": "m" },
            "asr": { "modelPath": "models/whisper", "device": "cpu" },
            "translation": {
                "provider": "compatible",
                "compatible": { "baseUrl": "http://example.com/v1", "model": "gpt" }
            }
        }));
        assert!(res.is_err());
    }
}
