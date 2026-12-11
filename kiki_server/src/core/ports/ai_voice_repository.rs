use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::core::domain::ai_voice::{
    AiVoiceSessionState, AiVoiceStatus, LearningEventType, LearningMemory,
};
use crate::core::errors::Result;

#[derive(Debug, Clone)]
pub struct AiVoiceEventRecord {
    pub session_id: String,
    pub user_id: String,
    pub scene_id: String,
    pub idempotency_key: String,
    pub action_id: String,
    pub action_sequence: u32,
    pub event_type: LearningEventType,
    pub item_id: Option<String>,
    pub result: String,
    pub hint_count: u32,
    pub metadata: Value,
    pub response: Value,
    pub client_occurred_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default)]
pub struct ProviderDailyUsage {
    pub calls: u32,
    pub audio_duration_ms: u64,
    pub synthesized_characters: u64,
}

#[derive(Debug, Clone)]
pub struct ProviderCallRecord {
    pub user_id: Option<String>,
    pub session_id: Option<String>,
    pub call_type: String,
    pub provider: String,
    pub model: Option<String>,
    pub status: String,
    pub latency_ms: u64,
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub audio_duration_ms: u32,
    pub synthesized_characters: u32,
    pub cache_hit: bool,
    pub error_code: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TtsCacheEntry {
    pub cache_key: String,
    pub provider: String,
    pub model: String,
    pub voice: String,
    pub language: Option<String>,
    pub audio_url: String,
    pub expires_at: DateTime<Utc>,
    pub synthesized_characters: u32,
}

#[async_trait]
pub trait AiVoiceRepository: Send + Sync {
    /// 并发重复创建时返回同一用户首次写入的会话。
    async fn create_session(
        &self,
        session: &AiVoiceSessionState,
        idempotency_key: &str,
    ) -> Result<AiVoiceSessionState>;

    /// 用户标识必须参与查询，防止跨账号读取会话。
    async fn find_session(
        &self,
        session_id: &str,
        user_id: &str,
    ) -> Result<Option<AiVoiceSessionState>>;

    /// 在一个事务内写入事件并推进动作；重复幂等键返回 false。
    async fn record_event_and_update_session(
        &self,
        event: &AiVoiceEventRecord,
        updated_session: &AiVoiceSessionState,
        updated_memory: Option<&LearningMemory>,
    ) -> Result<bool>;

    async fn find_memory(
        &self,
        user_id: &str,
        scene_id: &str,
        item_id: &str,
    ) -> Result<Option<LearningMemory>>;

    async fn find_due_memories(&self, user_id: &str, limit: u32) -> Result<Vec<LearningMemory>>;

    async fn find_event_response(
        &self,
        session_id: &str,
        user_id: &str,
        idempotency_key: &str,
    ) -> Result<Option<Value>>;

    /// `user_id=None` 表示查询当天全局用量。
    async fn provider_daily_usage(
        &self,
        user_id: Option<&str>,
        call_type: &str,
    ) -> Result<ProviderDailyUsage>;

    async fn record_provider_call(&self, call: &ProviderCallRecord) -> Result<()>;

    async fn find_tts_cache(&self, cache_key: &str) -> Result<Option<TtsCacheEntry>>;

    async fn save_tts_cache(&self, entry: &TtsCacheEntry) -> Result<()>;

    /// 会话结束更新必须具备幂等性；返回最终状态。
    async fn finish_session(
        &self,
        session_id: &str,
        user_id: &str,
        status: AiVoiceStatus,
        summary: &Value,
    ) -> Result<AiVoiceStatus>;
}
