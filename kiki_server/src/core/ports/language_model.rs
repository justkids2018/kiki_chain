use async_trait::async_trait;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerClassification {
    Target,
    Other,
    Uncertain,
}

#[derive(Debug, Clone)]
pub struct LanguageModelDecision {
    pub classification: AnswerClassification,
    pub input_tokens: u32,
    pub output_tokens: u32,
}

#[derive(Debug, Error)]
pub enum LanguageModelError {
    #[error("language model is not configured")]
    NotConfigured,
    #[error("language model timed out")]
    Timeout,
    #[error("language model quota exceeded")]
    QuotaExceeded,
    #[error("language model failed: {0}")]
    Provider(String),
}

#[async_trait]
pub trait LanguageModelProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn model(&self) -> &str;

    async fn classify_answer(
        &self,
        transcript: &str,
        target_chinese: &str,
        target_english: Option<&str>,
        other_known_answers: &[String],
    ) -> Result<LanguageModelDecision, LanguageModelError>;
}
