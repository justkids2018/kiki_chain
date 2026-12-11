use std::time::Duration;

use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};

use crate::core::ports::{SpeechProvider, SpeechProviderError, SpeechRecognition, SpeechSynthesis};

pub struct AlibabaSpeechProvider {
    client: Client,
    api_key: String,
    base_url: String,
    asr_model: String,
    tts_model: String,
    voice: String,
}

impl AlibabaSpeechProvider {
    pub fn from_env() -> Result<Self, SpeechProviderError> {
        let api_key =
            std::env::var("DASHSCOPE_API_KEY").map_err(|_| SpeechProviderError::NotConfigured)?;
        let workspace = std::env::var("DASHSCOPE_WORKSPACE_ID")
            .map_err(|_| SpeechProviderError::NotConfigured)?;
        let base_url = std::env::var("DASHSCOPE_BASE_URL")
            .unwrap_or_else(|_| format!("https://{workspace}.cn-beijing.maas.aliyuncs.com"));
        let voice =
            std::env::var("KIKI_COSYVOICE_ID").map_err(|_| SpeechProviderError::NotConfigured)?;
        let client = Client::builder()
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|error| SpeechProviderError::Provider(error.to_string()))?;
        Ok(Self {
            client,
            api_key,
            base_url: base_url.trim_end_matches('/').to_owned(),
            asr_model: std::env::var("KIKI_ASR_MODEL").unwrap_or_else(|_| "qwen3-asr-flash".into()),
            tts_model: std::env::var("KIKI_TTS_MODEL")
                .unwrap_or_else(|_| "cosyvoice-v3.5-flash".into()),
            voice,
        })
    }

    async fn json_request(&self, url: String, body: Value) -> Result<Value, SpeechProviderError> {
        let response = self
            .client
            .post(url)
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    SpeechProviderError::Timeout
                } else {
                    SpeechProviderError::Provider(error.to_string())
                }
            })?;
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            return Err(SpeechProviderError::QuotaExceeded);
        }
        let status = response.status();
        let value: Value = response
            .json()
            .await
            .map_err(|error| SpeechProviderError::Provider(error.to_string()))?;
        if !status.is_success() {
            let code = value
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            return Err(SpeechProviderError::Provider(format!(
                "HTTP {} ({code})",
                status.as_u16()
            )));
        }
        Ok(value)
    }
}

#[async_trait]
impl SpeechProvider for AlibabaSpeechProvider {
    fn name(&self) -> &'static str {
        "alibaba_model_studio"
    }

    async fn transcribe(
        &self,
        audio: &[u8],
        mime_type: &str,
        language: Option<&str>,
    ) -> Result<SpeechRecognition, SpeechProviderError> {
        if audio.is_empty() || audio.len() > 2 * 1024 * 1024 {
            return Err(SpeechProviderError::InvalidInput(
                "audio must be between 1 byte and 2 MB".into(),
            ));
        }
        if !matches!(
            mime_type,
            "audio/wav" | "audio/mpeg" | "audio/mp4" | "audio/ogg"
        ) {
            return Err(SpeechProviderError::InvalidInput(
                "supported formats are wav, mp3, m4a and ogg".into(),
            ));
        }
        let mut asr_options = json!({"enable_itn": false});
        if let Some(language) = language {
            asr_options["language"] = json!(language);
        }
        let data = format!("data:{mime_type};base64,{}", STANDARD.encode(audio));
        let value = self
            .json_request(
                format!("{}/compatible-mode/v1/chat/completions", self.base_url),
                json!({
                    "model": self.asr_model,
                    "messages": [{"role":"user","content":[{
                        "type":"input_audio","input_audio":{"data":data}
                    }]}],
                    "stream": false,
                    "asr_options": asr_options
                }),
            )
            .await?;
        let message = &value["choices"][0]["message"];
        let transcript = message["content"]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .ok_or_else(|| SpeechProviderError::Provider("empty ASR transcript".into()))?;
        let language = message["annotations"][0]["language"]
            .as_str()
            .map(str::to_owned);
        let duration_seconds = value["usage"]["seconds"].as_u64().map(|value| value as u32);
        Ok(SpeechRecognition {
            transcript: transcript.to_owned(),
            language,
            duration_seconds,
        })
    }

    async fn synthesize(
        &self,
        text: &str,
        language: Option<&str>,
    ) -> Result<SpeechSynthesis, SpeechProviderError> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 300 {
            return Err(SpeechProviderError::InvalidInput(
                "text must contain 1 to 300 characters".into(),
            ));
        }
        let mut input = json!({
            "text": text,
            "voice": self.voice,
            "format": "mp3",
            "sample_rate": 24000,
            "rate": 0.9,
            "instruction": "像亲切耐心的小朋友一样说话，语气自然，语速稍慢"
        });
        if let Some(language) = language {
            input["language_hints"] = json!([language]);
        }
        let value = self
            .json_request(
                format!(
                    "{}/api/v1/services/audio/tts/SpeechSynthesizer",
                    self.base_url
                ),
                json!({"model":self.tts_model,"input":input}),
            )
            .await?;
        let audio_url = value["output"]["audio"]["url"]
            .as_str()
            .ok_or_else(|| SpeechProviderError::Provider("missing TTS audio URL".into()))?;
        Ok(SpeechSynthesis {
            audio_url: audio_url.to_owned(),
            expires_at: value["output"]["audio"]["expires_at"].as_i64(),
            billed_characters: value["usage"]["characters"].as_u64().unwrap_or(0) as u32,
        })
    }
}
