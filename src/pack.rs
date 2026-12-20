//! What the server needs of a Strata pack: the `tokenizer/` folder in it.

use std::path::Path;

use anyhow::{ensure, Context, Result};
use basalt_http::{Files, Model, SamplingDefaults};

/// `vision`: a picture reader runs beside the engine, so a prompt may hold
/// pictures.
///
/// # Errors
/// A file that is missing or does not read, or a chat not written here.
pub fn read(tokenizer: &Path, vision: bool) -> Result<Model> {
    let file = |name: &str| {
        let path = tokenizer.join(name);
        std::fs::read(&path).with_context(|| path.display().to_string())
    };
    let template = String::from_utf8(file("chat_template.jinja")?).context("the chat template is not UTF-8")?;
    ensure!(
        is_qwen4(&template),
        "the chat template in {} is not Qwen4's, the only one written here",
        tokenizer.display()
    );
    let files = Files {
        vocab: file("vocab.json")?,
        types: file("token_type.json")?,
        merges: file("merges.txt")?,
        summary: file("tokenizer.json")?,
    };
    // A pack says nothing of sampling: what a request leaves out is the
    // engine's own default.
    Model::new(&files, SamplingDefaults::default(), false, vision)
}

/// Qwen4's template, known by what no other model's says. A dialogue written
/// in a guessed format would still come back as fluent text, only a worse one.
fn is_qwen4(template: &str) -> bool {
    [
        "<|im_start|>",
        "<|im_end|>",
        "Reasoning effort is set to ",
        "reasoning_effort",
        "'off'",
        "'<think>'",
        "'</think>'",
    ]
    .iter()
    .all(|part| template.contains(part))
}
