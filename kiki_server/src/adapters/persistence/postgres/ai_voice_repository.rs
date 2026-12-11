use async_trait::async_trait;
use sqlx::{PgPool, Row};

use crate::core::domain::ai_voice::{
    AiVoiceSessionState, AiVoiceStatus, EntrySource, LearningMemory, PreferredLanguage,
    SessionBudget,
};
use crate::core::errors::{DomainError, Result};
use crate::core::ports::{
    AiVoiceEventRecord, AiVoiceRepository, ProviderCallRecord, ProviderDailyUsage, TtsCacheEntry,
};

#[derive(Clone)]
pub struct PostgresAiVoiceRepository {
    pool: PgPool,
}

impl PostgresAiVoiceRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    fn status(value: &str) -> Result<AiVoiceStatus> {
        match value {
            "active" => Ok(AiVoiceStatus::Active),
            "completed" => Ok(AiVoiceStatus::Completed),
            "expired" => Ok(AiVoiceStatus::Expired),
            "cancelled" => Ok(AiVoiceStatus::Cancelled),
            _ => Err(DomainError::Infrastructure(
                "invalid AI voice status".into(),
            )),
        }
    }

    fn status_str(value: AiVoiceStatus) -> &'static str {
        match value {
            AiVoiceStatus::Active => "active",
            AiVoiceStatus::Completed => "completed",
            AiVoiceStatus::Expired => "expired",
            AiVoiceStatus::Cancelled => "cancelled",
        }
    }

    fn entry(value: &str) -> Result<EntrySource> {
        match value {
            "recommendation" => Ok(EntrySource::Recommendation),
            "voice_search" => Ok(EntrySource::VoiceSearch),
            "manual" => Ok(EntrySource::Manual),
            _ => Err(DomainError::Infrastructure("invalid AI voice entry".into())),
        }
    }

    fn language(value: &str) -> Result<PreferredLanguage> {
        match value {
            "zh" => Ok(PreferredLanguage::Zh),
            "en" => Ok(PreferredLanguage::En),
            "bilingual" => Ok(PreferredLanguage::Bilingual),
            _ => Err(DomainError::Infrastructure(
                "invalid AI voice language".into(),
            )),
        }
    }

    fn enum_json<T: serde::Serialize>(value: T) -> Result<String> {
        serde_json::to_value(value)?
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| DomainError::Infrastructure("invalid serialized enum".into()))
    }

    fn memory(row: &sqlx::postgres::PgRow) -> Result<LearningMemory> {
        let last_result = row
            .try_get::<Option<String>, _>("last_result")?
            .map(|value| serde_json::from_value(serde_json::Value::String(value)))
            .transpose()?;
        Ok(LearningMemory {
            user_id: row.try_get("user_id")?,
            scene_id: row.try_get("scene_id")?,
            item_id: row.try_get("item_id")?,
            independent_correct_count: row.try_get::<i32, _>("independent_correct_count")? as u32,
            prompted_count: row.try_get::<i32, _>("prompted_count")? as u32,
            incorrect_count: row.try_get::<i32, _>("incorrect_count")? as u32,
            speak_count: row.try_get::<i32, _>("speak_count")? as u32,
            stroke_view_count: row.try_get::<i32, _>("stroke_view_count")? as u32,
            writing_count: row.try_get::<i32, _>("writing_count")? as u32,
            mastery_score: row.try_get::<i16, _>("mastery_score")? as u8,
            last_result,
            last_learned_at: row.try_get("last_learned_at")?,
            next_review_at: row.try_get("next_review_at")?,
        })
    }
}

#[async_trait]
impl AiVoiceRepository for PostgresAiVoiceRepository {
    async fn create_session(
        &self,
        session: &AiVoiceSessionState,
        idempotency_key: &str,
    ) -> Result<AiVoiceSessionState> {
        let inserted = sqlx::query(
            r#"INSERT INTO ai_voice_sessions
            (id,user_id,scene_id,create_idempotency_key,status,entry_source,preferred_language,
             current_action,next_sequence,model_call_count,voice_call_count,expires_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
            ON CONFLICT (user_id,create_idempotency_key) DO NOTHING"#,
        )
        .bind(&session.id)
        .bind(&session.user_id)
        .bind(&session.scene_id)
        .bind(idempotency_key)
        .bind(Self::status_str(session.status))
        .bind(Self::enum_json(session.entry_source)?)
        .bind(Self::enum_json(session.preferred_language)?)
        .bind(serde_json::to_value(&session.current_action)?)
        .bind(session.next_sequence as i32)
        .bind(session.budget.model_calls as i32)
        .bind(session.budget.voice_calls as i32)
        .bind(session.expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("create AI voice session: {e}")))?;
        if inserted.rows_affected() == 1 {
            return Ok(session.clone());
        }
        let existing_id = sqlx::query_scalar::<_, String>(
            "SELECT id FROM ai_voice_sessions WHERE user_id=$1 AND create_idempotency_key=$2",
        )
        .bind(&session.user_id)
        .bind(idempotency_key)
        .fetch_one(&self.pool)
        .await?;
        self.find_session(&existing_id, &session.user_id)
            .await?
            .ok_or_else(|| DomainError::InvalidState("idempotent session missing".into()))
    }

    async fn find_session(
        &self,
        session_id: &str,
        user_id: &str,
    ) -> Result<Option<AiVoiceSessionState>> {
        let row = sqlx::query(
            r#"SELECT id,user_id,scene_id,status,entry_source,preferred_language,current_action,
               next_sequence,model_call_count,voice_call_count,expires_at
               FROM ai_voice_sessions WHERE id=$1 AND user_id=$2"#,
        )
        .bind(session_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("find AI voice session: {e}")))?;
        row.map(|row| {
            let current_action = row
                .try_get::<Option<serde_json::Value>, _>("current_action")?
                .map(serde_json::from_value)
                .transpose()?;
            Ok(AiVoiceSessionState {
                id: row.try_get("id")?,
                user_id: row.try_get("user_id")?,
                scene_id: row.try_get("scene_id")?,
                status: Self::status(row.try_get("status")?)?,
                entry_source: Self::entry(row.try_get("entry_source")?)?,
                preferred_language: Self::language(row.try_get("preferred_language")?)?,
                current_action,
                next_sequence: row.try_get::<i32, _>("next_sequence")? as u32,
                budget: SessionBudget {
                    model_calls: row.try_get::<i32, _>("model_call_count")? as u8,
                    voice_calls: row.try_get::<i32, _>("voice_call_count")? as u8,
                    ..Default::default()
                },
                expires_at: row.try_get("expires_at")?,
            })
        })
        .transpose()
    }

    async fn record_event_and_update_session(
        &self,
        event: &AiVoiceEventRecord,
        session: &AiVoiceSessionState,
        memory: Option<&LearningMemory>,
    ) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let inserted = sqlx::query(
            r#"INSERT INTO ai_voice_events
            (session_id,user_id,scene_id,idempotency_key,action_id,action_sequence,event_type,
             item_id,result,hint_count,metadata,response,client_occurred_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
            ON CONFLICT (session_id,idempotency_key) DO NOTHING"#,
        )
        .bind(&event.session_id)
        .bind(&event.user_id)
        .bind(&event.scene_id)
        .bind(&event.idempotency_key)
        .bind(&event.action_id)
        .bind(event.action_sequence as i32)
        .bind(Self::enum_json(event.event_type)?)
        .bind(&event.item_id)
        .bind(&event.result)
        .bind(event.hint_count as i32)
        .bind(&event.metadata)
        .bind(&event.response)
        .bind(event.client_occurred_at)
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() == 0 {
            tx.rollback().await?;
            return Ok(false);
        }
        let updated = sqlx::query(
            r#"UPDATE ai_voice_sessions SET current_action=$1,next_sequence=$2,
               model_call_count=$3,voice_call_count=$4,last_activity_at=CURRENT_TIMESTAMP
               WHERE id=$5 AND user_id=$6 AND status='active'"#,
        )
        .bind(serde_json::to_value(&session.current_action)?)
        .bind(session.next_sequence as i32)
        .bind(session.budget.model_calls as i32)
        .bind(session.budget.voice_calls as i32)
        .bind(&session.id)
        .bind(&session.user_id)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(DomainError::InvalidState(
                "session cannot be advanced".into(),
            ));
        }
        if let Some(memory) = memory {
            sqlx::query(
                r#"INSERT INTO ai_voice_learning_memory
                (user_id,scene_id,item_id,independent_correct_count,prompted_count,incorrect_count,
                 speak_count,stroke_view_count,writing_count,mastery_score,last_result,
                 last_learned_at,next_review_at,updated_at)
                VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,CURRENT_TIMESTAMP)
                ON CONFLICT (user_id,scene_id,item_id) DO UPDATE SET
                 independent_correct_count=EXCLUDED.independent_correct_count,
                 prompted_count=EXCLUDED.prompted_count,incorrect_count=EXCLUDED.incorrect_count,
                 speak_count=EXCLUDED.speak_count,stroke_view_count=EXCLUDED.stroke_view_count,
                 writing_count=EXCLUDED.writing_count,mastery_score=EXCLUDED.mastery_score,
                 last_result=EXCLUDED.last_result,last_learned_at=EXCLUDED.last_learned_at,
                 next_review_at=EXCLUDED.next_review_at,updated_at=CURRENT_TIMESTAMP"#,
            )
            .bind(&memory.user_id)
            .bind(&memory.scene_id)
            .bind(&memory.item_id)
            .bind(memory.independent_correct_count as i32)
            .bind(memory.prompted_count as i32)
            .bind(memory.incorrect_count as i32)
            .bind(memory.speak_count as i32)
            .bind(memory.stroke_view_count as i32)
            .bind(memory.writing_count as i32)
            .bind(memory.mastery_score as i16)
            .bind(memory.last_result.map(Self::enum_json).transpose()?)
            .bind(memory.last_learned_at)
            .bind(memory.next_review_at)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(true)
    }

    async fn find_memory(
        &self,
        user_id: &str,
        scene_id: &str,
        item_id: &str,
    ) -> Result<Option<LearningMemory>> {
        let row = sqlx::query(
            "SELECT * FROM ai_voice_learning_memory WHERE user_id=$1 AND scene_id=$2 AND item_id=$3",
        )
        .bind(user_id)
        .bind(scene_id)
        .bind(item_id)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(Self::memory).transpose()
    }

    async fn find_due_memories(&self, user_id: &str, limit: u32) -> Result<Vec<LearningMemory>> {
        let rows = sqlx::query(
            r#"SELECT * FROM ai_voice_learning_memory WHERE user_id=$1
               AND next_review_at <= CURRENT_TIMESTAMP
               ORDER BY mastery_score ASC,next_review_at ASC LIMIT $2"#,
        )
        .bind(user_id)
        .bind(limit.min(50) as i64)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(Self::memory).collect()
    }

    async fn find_event_response(
        &self,
        session_id: &str,
        user_id: &str,
        idempotency_key: &str,
    ) -> Result<Option<serde_json::Value>> {
        sqlx::query_scalar(
            r#"SELECT response FROM ai_voice_events
               WHERE session_id=$1 AND user_id=$2 AND idempotency_key=$3"#,
        )
        .bind(session_id)
        .bind(user_id)
        .bind(idempotency_key)
        .fetch_optional(&self.pool)
        .await
        .map_err(|error| {
            DomainError::Infrastructure(format!("find AI voice idempotent response: {error}"))
        })
    }

    async fn provider_daily_usage(
        &self,
        user_id: Option<&str>,
        call_type: &str,
    ) -> Result<ProviderDailyUsage> {
        let row = sqlx::query(
            r#"SELECT COUNT(*) AS calls,
               COALESCE(SUM(audio_duration_ms),0) AS audio_duration_ms,
               COALESCE(SUM(synthesized_characters),0) AS synthesized_characters
               FROM ai_voice_provider_calls
               WHERE created_at >= date_trunc('day',CURRENT_TIMESTAMP)
                 AND call_type=$1 AND ($2::varchar IS NULL OR user_id=$2)"#,
        )
        .bind(call_type)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(ProviderDailyUsage {
            calls: row.try_get::<i64, _>("calls")? as u32,
            audio_duration_ms: row.try_get::<i64, _>("audio_duration_ms")? as u64,
            synthesized_characters: row.try_get::<i64, _>("synthesized_characters")? as u64,
        })
    }

    async fn record_provider_call(&self, call: &ProviderCallRecord) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO ai_voice_provider_calls
               (user_id,session_id,call_type,provider,model,status,latency_ms,input_tokens,
                output_tokens,audio_duration_ms,synthesized_characters,cache_hit,error_code)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)"#,
        )
        .bind(&call.user_id)
        .bind(&call.session_id)
        .bind(&call.call_type)
        .bind(&call.provider)
        .bind(&call.model)
        .bind(&call.status)
        .bind(call.latency_ms.min(i32::MAX as u64) as i32)
        .bind(call.input_tokens as i32)
        .bind(call.output_tokens as i32)
        .bind(call.audio_duration_ms as i32)
        .bind(call.synthesized_characters as i32)
        .bind(call.cache_hit)
        .bind(&call.error_code)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn find_tts_cache(&self, cache_key: &str) -> Result<Option<TtsCacheEntry>> {
        let row = sqlx::query(
            r#"SELECT cache_key,provider,model,voice,language,audio_url,expires_at,
               synthesized_characters FROM ai_voice_tts_cache
               WHERE cache_key=$1 AND expires_at > CURRENT_TIMESTAMP"#,
        )
        .bind(cache_key)
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            Ok(TtsCacheEntry {
                cache_key: row.try_get("cache_key")?,
                provider: row.try_get("provider")?,
                model: row.try_get("model")?,
                voice: row.try_get("voice")?,
                language: row.try_get("language")?,
                audio_url: row.try_get("audio_url")?,
                expires_at: row.try_get("expires_at")?,
                synthesized_characters: row.try_get::<i32, _>("synthesized_characters")? as u32,
            })
        })
        .transpose()
    }

    async fn save_tts_cache(&self, entry: &TtsCacheEntry) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO ai_voice_tts_cache
               (cache_key,provider,model,voice,language,audio_url,expires_at,synthesized_characters)
               VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
               ON CONFLICT (cache_key) DO UPDATE SET audio_url=EXCLUDED.audio_url,
               expires_at=EXCLUDED.expires_at,synthesized_characters=EXCLUDED.synthesized_characters,
               updated_at=CURRENT_TIMESTAMP"#,
        )
        .bind(&entry.cache_key)
        .bind(&entry.provider)
        .bind(&entry.model)
        .bind(&entry.voice)
        .bind(&entry.language)
        .bind(&entry.audio_url)
        .bind(entry.expires_at)
        .bind(entry.synthesized_characters as i32)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn finish_session(
        &self,
        session_id: &str,
        user_id: &str,
        status: AiVoiceStatus,
        summary: &serde_json::Value,
    ) -> Result<AiVoiceStatus> {
        let row = sqlx::query(
            r#"UPDATE ai_voice_sessions SET status=$1,summary=$2,completed_at=CURRENT_TIMESTAMP,
               last_activity_at=CURRENT_TIMESTAMP WHERE id=$3 AND user_id=$4 AND status='active'
               RETURNING status"#,
        )
        .bind(Self::status_str(status))
        .bind(summary)
        .bind(session_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        if let Some(row) = row {
            return Self::status(row.try_get("status")?);
        }
        let existing = sqlx::query_scalar::<_, String>(
            "SELECT status FROM ai_voice_sessions WHERE id=$1 AND user_id=$2",
        )
        .bind(session_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        existing
            .map(|value| Self::status(&value))
            .transpose()?
            .ok_or_else(|| DomainError::NotFound("AI voice session not found".into()))
    }
}
