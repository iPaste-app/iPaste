use super::{
    engine, is_cjk_char,
    manifest::{ocr_install_status, ocr_model_dir},
    ImageOcrError, ImageOcrResult, ImageOcrWord, ImageSource,
};
use std::path::PathBuf;

pub(crate) fn recognize_image_text_inner(
    app: &tauri::AppHandle,
    ocr_service: &engine::OcrService,
    mode: &str,
    image_path: String,
) -> Result<ImageOcrResult, ImageOcrError> {
    let image_path = PathBuf::from(image_path);
    if !image_path.is_file() {
        return Err("图片文件不存在".to_string().into());
    }
    recognize(app, ocr_service, mode, ImageSource::File(&image_path))
}

pub(crate) fn recognize_image_bytes(
    app: &tauri::AppHandle,
    bytes: &[u8],
) -> Result<ImageOcrResult, ImageOcrError> {
    use tauri::Manager;
    let state = app.state::<crate::AppState>();
    let mode = state.store.settings()?.ocr_mode;
    recognize(app, &state.ocr_service, &mode, ImageSource::Encoded(bytes))
}

fn recognize(
    app: &tauri::AppHandle,
    ocr_service: &engine::OcrService,
    mode: &str,
    source: ImageSource<'_>,
) -> Result<ImageOcrResult, ImageOcrError> {
    let model_dir = ocr_model_dir(app)?;
    if !ocr_service.is_loaded(mode, &model_dir)? {
        let status = ocr_install_status(app, mode)?;
        if !status.installed {
            return Err(if status.needs_repair {
                ImageOcrError::ModelsIncomplete {
                    missing_files: status.missing_files,
                }
            } else {
                ImageOcrError::ModelsMissing {
                    missing_files: status.missing_files,
                }
            });
        }
    }

    let output = ocr_service.recognize(mode, &model_dir, source)?;
    let text = output
        .lines
        .iter()
        .map(|line| line.text.trim())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let words = paddle_ocr_words(&output.lines);
    Ok(ImageOcrResult {
        text,
        engine: format!("{}:{}", engine::ENGINE_ID, output.model_set),
        language: engine::LANGUAGE.to_string(),
        words,
    })
}

#[derive(Debug)]
struct WeightedOcrToken {
    text: String,
    start: f64,
    end: f64,
}

fn paddle_ocr_words(lines: &[engine::RecognizedLine]) -> Vec<ImageOcrWord> {
    let mut words = Vec::new();
    for (line_index, line) in lines.iter().enumerate() {
        let tokens = weighted_ocr_tokens(&line.text);
        let min_x = line
            .points
            .iter()
            .map(|point| point[0] as f64)
            .fold(f64::INFINITY, f64::min);
        let max_x = line
            .points
            .iter()
            .map(|point| point[0] as f64)
            .fold(f64::NEG_INFINITY, f64::max);
        let min_y = line
            .points
            .iter()
            .map(|point| point[1] as f64)
            .fold(f64::INFINITY, f64::min);
        let max_y = line
            .points
            .iter()
            .map(|point| point[1] as f64)
            .fold(f64::NEG_INFINITY, f64::max);
        let width = (max_x - min_x).max(1.0);
        let height = (max_y - min_y).max(1.0);
        let confidence = (line.score as f64 * 100.0).clamp(0.0, 100.0);

        if tokens.is_empty() {
            continue;
        }

        let total_weight = tokens.last().map(|token| token.end).unwrap_or(1.0).max(1.0);
        let is_vertical = height > width * 1.2;
        for (word_index, token) in tokens.into_iter().enumerate() {
            let start_ratio = (token.start / total_weight).clamp(0.0, 1.0);
            let end_ratio = (token.end / total_weight).clamp(start_ratio, 1.0);
            let (left, top, token_width, token_height) = if is_vertical {
                let top = min_y + height * start_ratio;
                (
                    min_x,
                    top,
                    width,
                    (height * (end_ratio - start_ratio)).max(1.0),
                )
            } else {
                let left = min_x + width * start_ratio;
                (
                    left,
                    min_y,
                    (width * (end_ratio - start_ratio)).max(1.0),
                    height,
                )
            };
            words.push(ImageOcrWord {
                text: token.text,
                left,
                top,
                width: token_width,
                height: token_height,
                confidence,
                block_index: 0,
                paragraph_index: 0,
                line_index: line_index as i64,
                word_index: word_index as i64,
            });
        }
    }
    words
}

fn weighted_ocr_tokens(text: &str) -> Vec<WeightedOcrToken> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut current_start = 0.0;
    let mut position = 0.0;

    for char in text.chars() {
        let weight = ocr_char_weight(char);
        if char.is_whitespace() {
            push_weighted_ocr_token(&mut tokens, &mut current, current_start, position);
            position += weight;
            current_start = position;
            continue;
        }

        if is_cjk_char(char) {
            push_weighted_ocr_token(&mut tokens, &mut current, current_start, position);
            let end = position + weight;
            tokens.push(WeightedOcrToken {
                text: char.to_string(),
                start: position,
                end,
            });
            position = end;
            current_start = position;
            continue;
        }

        if current.is_empty() {
            current_start = position;
        }
        current.push(char);
        position += weight;
    }

    push_weighted_ocr_token(&mut tokens, &mut current, current_start, position);
    tokens
}

fn push_weighted_ocr_token(
    tokens: &mut Vec<WeightedOcrToken>,
    current: &mut String,
    start: f64,
    end: f64,
) {
    if !current.is_empty() && end > start {
        tokens.push(WeightedOcrToken {
            text: std::mem::take(current),
            start,
            end,
        });
    }
}

fn ocr_char_weight(char: char) -> f64 {
    if char.is_whitespace() {
        0.5
    } else if is_cjk_char(char) {
        1.0
    } else if char.is_ascii() {
        0.55
    } else {
        0.75
    }
}
