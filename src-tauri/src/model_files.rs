use std::fs;
use std::path::Path;

pub fn model_prepared(directory: &Path) -> bool {
    let required = ["config.json", "model.bin", "tokenizer.json"];
    let has_required = required.iter().all(|file| {
        fs::metadata(directory.join(file))
            .map(|m| m.is_file() && m.len() > 0)
            .unwrap_or(false)
    });
    if !has_required {
        return false;
    }
    ["vocabulary.json", "vocabulary.txt"].iter().any(|file| {
        fs::metadata(directory.join(file))
            .map(|m| m.is_file() && m.len() > 0)
            .unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_dir_is_not_prepared() {
        assert!(!model_prepared(Path::new("nonexistent-model-dir-12345")));
    }
}
