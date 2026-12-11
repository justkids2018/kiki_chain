use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Duration, Utc};

use crate::core::ports::{
    AiVoiceRepository, ProviderCallRecord, SpeechProvider, SpeechProviderError, TtsCacheEntry,
};

/// Kiki 的统一发声入口。供应商不可用、额度不足或网络失败时静默降级为文字。
pub struct KikiSpeechService {
    repository: Arc<dyn AiVoiceRepository>,
    provider: Option<Arc<dyn SpeechProvider>>,
}

impl KikiSpeechService {
    pub fn new(
        repository: Arc<dyn AiVoiceRepository>,
        provider: Option<Arc<dyn SpeechProvider>>,
    ) -> Self {
        Self {
            repository,
            provider,
        }
    }

    pub async fn synthesize(
        &self,
        user_id: &str,
        session_id: Option<&str>,
        text: &str,
        language: Option<&str>,
    ) -> Option<String> {
        let provider = self.provider.as_ref()?;
        let model =
            std::env::var("KIKI_TTS_MODEL").unwrap_or_else(|_| "cosyvoice-v3.5-flash".into());
        let voice = std::env::var("KIKI_COSYVOICE_ID").ok()?;
        let cache_key = Self::cache_key(&model, &voice, language, text);

        match self.repository.find_tts_cache(&cache_key).await {
            Ok(Some(cached)) if cached.expires_at > Utc::now() => {
                self.audit(
                    provider.as_ref(),
                    user_id,
                    session_id,
                    &model,
                    "success",
                    0,
                    0,
                    true,
                    None,
                )
                .await;
                return Some(cached.audio_url);
            }
            Ok(_) => {}
            Err(_) => return None,
        }

        let characters = text.chars().count() as u64;
        if !self.within_daily_limit(user_id, characters).await {
            return None;
        }

        let started = Instant::now();
        let synthesis = provider.synthesize(text, language).await;
        let latency_ms = started.elapsed().as_millis() as u64;
        match synthesis {
            Ok(value) => {
                self.audit(
                    provider.as_ref(),
                    user_id,
                    session_id,
                    &model,
                    "success",
                    latency_ms,
                    value.billed_characters,
                    false,
                    None,
                )
                .await;
                let expires_at = value
                    .expires_at
                    .and_then(|seconds| DateTime::<Utc>::from_timestamp(seconds, 0))
                    .unwrap_or_else(|| Utc::now() + Duration::hours(23));
                let entry = TtsCacheEntry {
                    cache_key,
                    provider: provider.name().into(),
                    model,
                    voice,
                    language: language.map(str::to_owned),
                    audio_url: value.audio_url.clone(),
                    expires_at,
                    synthesized_characters: value.billed_characters,
                };
                let _ = self.repository.save_tts_cache(&entry).await;
                Some(value.audio_url)
            }
            Err(error) => {
                self.audit(
                    provider.as_ref(),
                    user_id,
                    session_id,
                    &model,
                    "failed",
                    latency_ms,
                    0,
                    false,
                    Some(Self::error_code(&error).into()),
                )
                .await;
                None
            }
        }
    }

    async fn within_daily_limit(&self, user_id: &str, characters: u64) -> bool {
        let user = self
            .repository
            .provider_daily_usage(Some(user_id), "tts")
            .await;
        let global = self.repository.provider_daily_usage(None, "tts").await;
        match (user, global) {
            (Ok(user), Ok(global)) => {
                user.synthesized_characters + characters
                    <= Self::daily_limit("KIKI_AI_VOICE_USER_TTS_CHARACTERS", 500)
                    && global.synthesized_characters + characters
                        <= Self::daily_limit("KIKI_AI_VOICE_GLOBAL_TTS_CHARACTERS", 2_000)
            }
            _ => false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn audit(
        &self,
        provider: &dyn SpeechProvider,
        user_id: &str,
        session_id: Option<&str>,
        model: &str,
        status: &str,
        latency_ms: u64,
        synthesized_characters: u32,
        cache_hit: bool,
        error_code: Option<String>,
    ) {
        let _ = self
            .repository
            .record_provider_call(&ProviderCallRecord {
                user_id: Some(user_id.into()),
                session_id: session_id.map(str::to_owned),
                call_type: "tts".into(),
                provider: provider.name().into(),
                model: Some(model.into()),
                status: status.into(),
                latency_ms,
                input_tokens: 0,
                output_tokens: 0,
                audio_duration_ms: 0,
                synthesized_characters,
                cache_hit,
                error_code,
            })
            .await;
    }

    fn daily_limit(name: &str, default: u64) -> u64 {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
            .filter(|value| *value > 0)
            .unwrap_or(default)
    }

    fn cache_key(model: &str, voice: &str, language: Option<&str>, text: &str) -> String {
        let mut hasher = DefaultHasher::new();
        (model, voice, language, text).hash(&mut hasher);
        format!("kiki-tts-v1-{:016x}", hasher.finish())
    }

    fn error_code(error: &SpeechProviderError) -> &'static str {
        match error {
            SpeechProviderError::NotConfigured => "not_configured",
            SpeechProviderError::InvalidInput(_) => "invalid_input",
            SpeechProviderError::QuotaExceeded => "quota_exceeded",
            SpeechProviderError::Timeout => "timeout",
            SpeechProviderError::Provider(_) => "provider_error",
        }
    }
}
