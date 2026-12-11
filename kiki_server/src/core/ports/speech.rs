use async_trait::async_trait;
use thiserror::Error;

#[derive(Debug, Clone)]
pub struct SpeechRecognition {
    pub transcript: String,
    pub language: Option<String>,
    pub duration_seconds: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct SpeechSynthesis {
    pub audio_url: String,
    pub expires_at: Option<i64>,
    pub billed_characters: u32,
}

#[derive(Debug, Error)]
pub enum SpeechProviderError {
    #[error("speech provider is not configured")]
    NotConfigured,
    #[error("unsupported audio input: {0}")]
    InvalidInput(String),
    #[error("speech provider quota exceeded")]
    QuotaExceeded,
    #[error("speech provider timed out")]
    Timeout,
    #[error("speech provider failed: {0}")]
    Provider(String),
}

#[async_trait]
pub trait SpeechProvider: Send + Sync {
    fn name(&self) -> &'static str;

    async fn transcribe(
        &self,
        audio: &[u8],
        mime_type: &str,
        language: Option<&str>,
    ) -> Result<SpeechRecognition, SpeechProviderError>;

    async fn synthesize(
        &self,
        text: &str,
        language: Option<&str>,
    ) -> Result<SpeechSynthesis, SpeechProviderError>;
}
