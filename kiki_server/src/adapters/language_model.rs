use std::time::Duration;

use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};

use crate::core::ports::{
    AnswerClassification, LanguageModelDecision, LanguageModelError, LanguageModelProvider,
};

pub struct DeepSeekLanguageModelProvider {
    client: Client,
    api_key: String,
    base_url: String,
    model: String,
}

impl DeepSeekLanguageModelProvider {
    pub fn from_env() -> Result<Self, LanguageModelError> {
        let api_key =
            std::env::var("DEEPSEEK_API_KEY").map_err(|_| LanguageModelError::NotConfigured)?;
        let client = Client::builder()
            .timeout(Duration::from_secs(8))
            .build()
            .map_err(|error| LanguageModelError::Provider(error.to_string()))?;
        Ok(Self {
            client,
            api_key,
            base_url: std::env::var("DEEPSEEK_BASE_URL")
                .unwrap_or_else(|_| "https://api.deepseek.com".into())
                .trim_end_matches('/')
                .to_owned(),
            model: std::env::var("KIKI_LLM_MODEL").unwrap_or_else(|_| "deepseek-v4-flash".into()),
        })
    }
}

#[async_trait]
impl LanguageModelProvider for DeepSeekLanguageModelProvider {
    fn name(&self) -> &'static str {
        "deepseek"
    }

    fn model(&self) -> &str {
        &self.model
    }

    async fn classify_answer(
        &self,
        transcript: &str,
        target_chinese: &str,
        target_english: Option<&str>,
        other_known_answers: &[String],
    ) -> Result<LanguageModelDecision, LanguageModelError> {
        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&json!({
                "model": self.model,
                "temperature": 0,
                "max_tokens": 32,
                "response_format": {"type": "json_object"},
                "messages": [
                    {"role": "system", "content": "Classify a child's short answer. Return JSON only: {\"classification\":\"target|other|uncertain\"}. Never add facts. Use target only when the utterance clearly means the target word."},
                    {"role": "user", "content": format!("utterance={transcript:?}; target_zh={target_chinese:?}; target_en={target_english:?}; other_known={other_known_answers:?}")}
                ]
            }))
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    LanguageModelError::Timeout
                } else {
                    LanguageModelError::Provider(error.to_string())
                }
            })?;
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            return Err(LanguageModelError::QuotaExceeded);
        }
        let status = response.status();
        let value: Value = response
            .json()
            .await
            .map_err(|error| LanguageModelError::Provider(error.to_string()))?;
        if !status.is_success() {
            return Err(LanguageModelError::Provider(format!(
                "HTTP {}",
                status.as_u16()
            )));
        }
        let content = value["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| LanguageModelError::Provider("empty model response".into()))?;
        let parsed: Value = serde_json::from_str(content)
            .map_err(|_| LanguageModelError::Provider("invalid JSON response".into()))?;
        let classification = match parsed["classification"].as_str() {
            Some("target") => AnswerClassification::Target,
            Some("other") => AnswerClassification::Other,
            _ => AnswerClassification::Uncertain,
        };
        Ok(LanguageModelDecision {
            classification,
            input_tokens: value["usage"]["prompt_tokens"].as_u64().unwrap_or(0) as u32,
            output_tokens: value["usage"]["completion_tokens"].as_u64().unwrap_or(0) as u32,
        })
    }
}
