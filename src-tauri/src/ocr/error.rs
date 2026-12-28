use serde::Serialize;

/// Stable error codes let the UI offer an action without parsing diagnostic text.
#[derive(Debug, Serialize)]
#[serde(
    tag = "code",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ImageOcrError {
    #[cfg(target_os = "windows")]
    ModelsMissing {
        missing_files: Vec<String>,
    },
    #[cfg(target_os = "windows")]
    ModelsIncomplete {
        missing_files: Vec<String>,
    },
    RecognitionFailed {
        message: String,
    },
}

impl From<String> for ImageOcrError {
    fn from(message: String) -> Self {
        Self::RecognitionFailed { message }
    }
}
