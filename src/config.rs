use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

use crate::indent_rules::{IndentRules, IndentStyle};

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct FormatConfig {
    pub indent_width: usize,
    pub max_line_width: usize,
    pub trailing_newline: bool,
    pub blank_lines_between_top_level: usize,
    pub one_line_threshold: usize,
    /// User-specified indent rule overrides (form name -> indent style).
    /// Merged on top of language defaults.
    #[serde(default)]
    pub indent_rules: HashMap<String, IndentStyle>,
}

impl Default for FormatConfig {
    fn default() -> Self {
        FormatConfig {
            indent_width: 2,
            max_line_width: 80,
            trailing_newline: true,
            blank_lines_between_top_level: 1,
            one_line_threshold: 40,
            indent_rules: HashMap::new(),
        }
    }
}

impl FormatConfig {
    /// Build the effective indent rules: language defaults merged with user overrides.
    pub fn effective_indent_rules(&self, lang: Option<crate::language::Language>) -> IndentRules {
        let mut rules = crate::indent_rules::default_rules(lang);
        for (name, style) in &self.indent_rules {
            rules.insert(name.clone(), *style);
        }
        rules
    }
}

/// Load config with precedence: explicit path > .sexp-edit.json > ~/.config > defaults.
pub fn load_config(explicit_path: Option<&Path>) -> FormatConfig {
    if let Some(path) = explicit_path
        && let Ok(cfg) = try_load(path)
    {
        return cfg;
    }

    if let Ok(cfg) = try_load(Path::new(".sexp-edit.json")) {
        return cfg;
    }

    if let Some(config_dir) = dirs_path()
        && let Ok(cfg) = try_load(&config_dir.join("config.json"))
    {
        return cfg;
    }

    FormatConfig::default()
}

fn try_load(path: &Path) -> Result<FormatConfig, ()> {
    let content = std::fs::read_to_string(path).map_err(|_| ())?;
    serde_json::from_str(&content).map_err(|_| ())
}

fn dirs_path() -> Option<std::path::PathBuf> {
    // ~/.config/sexp-edit/
    let home = std::env::var("HOME").ok()?;
    Some(
        std::path::PathBuf::from(home)
            .join(".config")
            .join("sexp-edit"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config() {
        let cfg = FormatConfig::default();
        assert_eq!(cfg.indent_width, 2);
        assert_eq!(cfg.max_line_width, 80);
        assert!(cfg.trailing_newline);
        assert_eq!(cfg.blank_lines_between_top_level, 1);
        assert_eq!(cfg.one_line_threshold, 40);
    }

    #[test]
    fn partial_json_config() {
        let json = r#"{"indent_width": 4}"#;
        let cfg: FormatConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.indent_width, 4);
        assert_eq!(cfg.max_line_width, 80); // default
    }
}
