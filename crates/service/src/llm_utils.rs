//! LLM utilities for chat and inference.

/// Strip `<think>` and `</think>` reasoning blocks from model output.
/// Reasoning models (MiniMax, DeepSeek-R1, etc.) wrap chain-of-thought in these tags.
pub fn strip_thinking_tags(text: &str) -> String {
    let mut result = text.to_string();
    while let Some(start) = result.find("<think>") {
        if let Some(end) = result.find("</think>") {
            let block_end = end + "</think>".len();
            result = format!("{}{}", &result[..start], &result[block_end..]);
        } else {
            result = result[..start].to_string();
            break;
        }
    }
    result.trim().to_string()
}
