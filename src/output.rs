use serde::Serialize;

#[derive(Serialize)]
pub struct JsonOutput {
    pub success: bool,
    pub changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub corrections: Vec<Correction>,
    pub correction_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonError>,
}

#[derive(Serialize)]
pub struct Correction {
    pub line: usize,
    pub col: usize,
    pub description: String,
}

#[derive(Serialize)]
pub struct JsonError {
    pub name: String,
    pub message: String,
    pub line: usize,
    pub col: usize,
}

pub fn build_success_output(input: &str, output: &str, file: Option<&str>) -> JsonOutput {
    let changed = input != output;
    let corrections = if changed {
        compute_corrections(input, output)
    } else {
        vec![]
    };
    let correction_count = corrections.len();
    JsonOutput {
        success: true,
        changed,
        file: file.map(String::from),
        corrections,
        correction_count,
        error: None,
    }
}

pub fn build_error_output(error: &parinfer_rust::types::Error, file: Option<&str>) -> JsonOutput {
    JsonOutput {
        success: false,
        changed: false,
        file: file.map(String::from),
        corrections: vec![],
        correction_count: 0,
        error: Some(JsonError {
            name: format!("{:?}", error.name),
            message: error.message.clone(),
            line: error.line_no,
            col: error.x,
        }),
    }
}

fn compute_corrections(input: &str, output: &str) -> Vec<Correction> {
    let input_lines: Vec<&str> = input.lines().collect();
    let output_lines: Vec<&str> = output.lines().collect();
    let mut corrections = Vec::new();

    let max_lines = input_lines.len().max(output_lines.len());
    for i in 0..max_lines {
        let input_line = input_lines.get(i).copied().unwrap_or("");
        let output_line = output_lines.get(i).copied().unwrap_or("");

        if input_line != output_line {
            let col = input_line
                .chars()
                .zip(output_line.chars())
                .position(|(a, b)| a != b)
                .unwrap_or(input_line.len().min(output_line.len()));

            corrections.push(Correction {
                line: i + 1,
                col: col + 1,
                description: "Closing delimiters adjusted".to_string(),
            });
        }
    }

    corrections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_changes() {
        let out = build_success_output("(foo bar)", "(foo bar)", None);
        assert!(out.success);
        assert!(!out.changed);
        assert_eq!(out.correction_count, 0);
        assert!(out.corrections.is_empty());
    }

    #[test]
    fn with_changes() {
        let out = build_success_output("(foo bar", "(foo bar)", None);
        assert!(out.success);
        assert!(out.changed);
        assert_eq!(out.correction_count, 1);
        assert_eq!(out.corrections[0].line, 1);
    }

    #[test]
    fn with_file() {
        let out = build_success_output("(foo)", "(foo)", Some("test.clj"));
        assert_eq!(out.file.as_deref(), Some("test.clj"));
    }

    #[test]
    fn json_serialization() {
        let out = build_success_output("(foo", "(foo)", None);
        let json = serde_json::to_string(&out).unwrap();
        assert!(json.contains("\"success\":true"));
        assert!(json.contains("\"changed\":true"));
        assert!(json.contains("\"correction_count\":1"));
    }
}
