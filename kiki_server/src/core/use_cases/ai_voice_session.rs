use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::core::domain::ai_voice::{
    AiVoiceSessionState, AiVoiceStatus, EntrySource, LearningEventType, LearningMemory,
    MemoryOutcome, PreferredLanguage, SessionBudget, TeachingAction, TeachingActionType,
};
use crate::core::errors::{DomainError, Result};
use crate::core::ports::{
    AiVoiceEventRecord, AiVoiceRepository, AnswerClassification, LanguageModelProvider,
    ProviderCallRecord, SceneRepository, SpeechProvider, SpeechProviderError,
};
use crate::core::use_cases::{CardTeachingParser, DeterministicTeachingPlanner, KikiSpeechService};

pub struct CreateAiVoiceSessionCommand {
    pub user_id: String,
    pub idempotency_key: String,
    pub scene_id: String,
    pub entry_source: EntrySource,
    pub preferred_language: PreferredLanguage,
}

pub struct SubmitAiVoiceEventCommand {
    pub user_id: String,
    pub session_id: String,
    pub idempotency_key: String,
    pub action_id: String,
    pub event_type: LearningEventType,
    pub item_id: Option<String>,
    pub hint_count: u32,
    pub client_occurred_at: Option<DateTime<Utc>>,
    pub consume_voice_call: bool,
    pub consume_model_call: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitAiVoiceEventResult {
    pub accepted: bool,
    pub result: String,
    pub action: TeachingAction,
    pub mastery_score: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubmitAiVoiceAnswerResult {
    pub transcript: String,
    pub confidence: Option<f32>,
    pub answer: String,
    pub action: TeachingAction,
    pub mastery_score: Option<u8>,
    pub degraded: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FinishAiVoiceSessionResult {
    pub status: AiVoiceStatus,
    pub summary: serde_json::Value,
    pub stars: u8,
    pub closing_text: String,
    pub closing_audio_url: Option<String>,
}

pub struct AiVoiceSessionUseCase {
    sessions: Arc<dyn AiVoiceRepository>,
    scenes: Arc<dyn SceneRepository>,
    parser: CardTeachingParser,
    planner: DeterministicTeachingPlanner,
    speech: Option<Arc<dyn SpeechProvider>>,
    language_model: Option<Arc<dyn LanguageModelProvider>>,
    kiki_speech: Arc<KikiSpeechService>,
}

impl AiVoiceSessionUseCase {
    pub fn new(
        sessions: Arc<dyn AiVoiceRepository>,
        scenes: Arc<dyn SceneRepository>,
        speech: Option<Arc<dyn SpeechProvider>>,
        language_model: Option<Arc<dyn LanguageModelProvider>>,
        kiki_speech: Arc<KikiSpeechService>,
    ) -> Self {
        Self {
            sessions,
            scenes,
            parser: CardTeachingParser,
            planner: DeterministicTeachingPlanner,
            speech,
            language_model,
            kiki_speech,
        }
    }

    pub async fn create_session(
        &self,
        command: CreateAiVoiceSessionCommand,
    ) -> Result<AiVoiceSessionState> {
        let scene = self
            .scenes
            .find_scene_detail(&command.scene_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("scene not found".into()))?;
        if !scene.scene.is_visible {
            return Err(DomainError::NotFound("scene not found".into()));
        }
        let catalog = self.parser.parse(&scene.items)?;
        let first = self.planner.first_action(&catalog.items, 1)?;
        let now = Utc::now();
        let mut session = AiVoiceSessionState {
            id: Uuid::new_v4().to_string(),
            user_id: command.user_id,
            status: AiVoiceStatus::Active,
            scene_id: command.scene_id,
            entry_source: command.entry_source,
            preferred_language: command.preferred_language,
            current_action: None,
            next_sequence: 1,
            budget: SessionBudget::default(),
            expires_at: now + Duration::minutes(30),
        };
        let mut first_action = first.action;
        self.enrich_action_audio(
            &session.user_id,
            None,
            session.preferred_language,
            &mut first_action,
        )
        .await;
        session.set_action(first_action, &catalog.capabilities)?;
        if command.idempotency_key.trim().is_empty() {
            return Err(DomainError::Validation(
                "idempotency key is required".into(),
            ));
        }
        self.sessions
            .create_session(&session, &command.idempotency_key)
            .await
    }

    pub async fn get_session(
        &self,
        user_id: &str,
        session_id: &str,
    ) -> Result<AiVoiceSessionState> {
        self.sessions
            .find_session(session_id, user_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("AI voice session not found".into()))
    }

    pub async fn submit_event(
        &self,
        command: SubmitAiVoiceEventCommand,
    ) -> Result<SubmitAiVoiceEventResult> {
        if command.idempotency_key.trim().is_empty() {
            return Err(DomainError::Validation(
                "idempotency key is required".into(),
            ));
        }
        if let Some(response) = self
            .sessions
            .find_event_response(
                &command.session_id,
                &command.user_id,
                &command.idempotency_key,
            )
            .await?
        {
            return serde_json::from_value(response).map_err(Into::into);
        }
        let mut session = self
            .get_session(&command.user_id, &command.session_id)
            .await?;
        if command.consume_voice_call {
            session.budget.consume_voice_call()?;
        }
        if command.consume_model_call {
            session.budget.consume_model_call()?;
        }
        if session.expires_at <= Utc::now() {
            self.sessions
                .finish_session(
                    &session.id,
                    &session.user_id,
                    AiVoiceStatus::Expired,
                    &json!({"reason":"timeout"}),
                )
                .await?;
            return Err(DomainError::InvalidState("AI voice session expired".into()));
        }
        session.accept_event(&command.action_id, command.event_type)?;
        let current = session
            .current_action
            .as_ref()
            .ok_or_else(|| DomainError::InvalidState("session has no active action".into()))?;
        let target_item_id = current
            .target_item_id
            .as_deref()
            .ok_or_else(|| DomainError::InvalidState("active action has no target".into()))?;
        if command.event_type == LearningEventType::TapCorrect
            && command.item_id.as_deref() != Some(target_item_id)
        {
            return Err(DomainError::Validation(
                "correct tap does not match target item".into(),
            ));
        }

        let scene = self
            .scenes
            .find_scene_detail(&session.scene_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("scene not found".into()))?;
        let catalog = self.parser.parse(&scene.items)?;
        let decision = self.planner.next_action(
            &catalog.items,
            target_item_id,
            command.event_type,
            session.next_sequence,
        )?;
        let action_sequence = current.sequence;
        let result = Self::event_result(command.event_type);
        let mut memory = self
            .sessions
            .find_memory(&session.user_id, &session.scene_id, target_item_id)
            .await?
            .unwrap_or_else(|| {
                LearningMemory::new(
                    session.user_id.clone(),
                    session.scene_id.clone(),
                    target_item_id.to_owned(),
                )
            });
        let outcome = Self::memory_outcome(command.event_type, command.hint_count);
        if let Some(outcome) = outcome {
            memory.apply(outcome, Utc::now());
        }
        let mut next_action = decision.action;
        self.enrich_action_audio(
            &session.user_id,
            Some(&session.id),
            session.preferred_language,
            &mut next_action,
        )
        .await;
        session.set_action(next_action.clone(), &catalog.capabilities)?;

        let response = SubmitAiVoiceEventResult {
            accepted: true,
            result: result.into(),
            action: next_action,
            mastery_score: outcome.map(|_| memory.mastery_score),
        };
        let event = AiVoiceEventRecord {
            session_id: session.id.clone(),
            user_id: session.user_id.clone(),
            scene_id: session.scene_id.clone(),
            idempotency_key: command.idempotency_key,
            action_id: command.action_id,
            action_sequence,
            event_type: command.event_type,
            item_id: command.item_id,
            result: result.into(),
            hint_count: command.hint_count,
            metadata: json!({}),
            response: serde_json::to_value(&response)?,
            client_occurred_at: command.client_occurred_at,
        };
        let accepted = self
            .sessions
            .record_event_and_update_session(&event, &session, outcome.map(|_| &memory))
            .await?;
        if accepted {
            return Ok(response);
        }
        let stored = self
            .sessions
            .find_event_response(&session.id, &session.user_id, &event.idempotency_key)
            .await?
            .ok_or_else(|| DomainError::InvalidState("idempotent response missing".into()))?;
        serde_json::from_value(stored).map_err(Into::into)
    }

    pub async fn submit_voice(
        &self,
        user_id: String,
        session_id: String,
        idempotency_key: String,
        action_id: String,
        audio: &[u8],
        mime_type: &str,
        duration_ms: u32,
    ) -> Result<SubmitAiVoiceAnswerResult> {
        if duration_ms == 0 || duration_ms > 15_000 {
            return Err(DomainError::Validation(
                "voice answer must be between 1 and 15 seconds".into(),
            ));
        }
        if let Some(response) = self
            .sessions
            .find_event_response(&session_id, &user_id, &idempotency_key)
            .await?
        {
            let stored: SubmitAiVoiceEventResult = serde_json::from_value(response)?;
            return Ok(SubmitAiVoiceAnswerResult {
                transcript: String::new(),
                confidence: None,
                answer: stored.result,
                action: stored.action,
                mastery_score: stored.mastery_score,
                degraded: false,
            });
        }
        let session = self.get_session(&user_id, &session_id).await?;
        session.accept_event(&action_id, LearningEventType::SpeechUncertain)?;
        let current = session
            .current_action
            .as_ref()
            .ok_or_else(|| DomainError::InvalidState("session has no active action".into()))?;
        if current.action_type != TeachingActionType::AskSpeak {
            return Err(DomainError::InvalidState(
                "active action does not accept voice".into(),
            ));
        }
        let target_id = current
            .target_item_id
            .as_deref()
            .ok_or_else(|| DomainError::InvalidState("voice action has no target".into()))?;
        let scene = self
            .scenes
            .find_scene_detail(&session.scene_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("scene not found".into()))?;
        let catalog = self.parser.parse(&scene.items)?;
        let target = catalog
            .items
            .iter()
            .find(|item| item.id == target_id)
            .ok_or_else(|| DomainError::NotFound("teaching item not found".into()))?;
        let Some(speech) = &self.speech else {
            return Ok(Self::degraded_voice(current.clone()));
        };
        let user_usage = self
            .sessions
            .provider_daily_usage(Some(&user_id), "asr")
            .await;
        let global_usage = self.sessions.provider_daily_usage(None, "asr").await;
        let within_limit = match (user_usage, global_usage) {
            (Ok(user), Ok(global)) => {
                user.audio_duration_ms + duration_ms as u64
                    <= Self::daily_limit("KIKI_AI_VOICE_USER_ASR_SECONDS", 75) * 1000
                    && global.audio_duration_ms + duration_ms as u64
                        <= Self::daily_limit("KIKI_AI_VOICE_GLOBAL_ASR_SECONDS", 400) * 1000
            }
            _ => false,
        };
        if !within_limit {
            return Ok(Self::degraded_voice(current.clone()));
        }
        let language = match session.preferred_language {
            PreferredLanguage::Zh => Some("zh"),
            PreferredLanguage::En => Some("en"),
            PreferredLanguage::Bilingual => None,
        };
        let started = Instant::now();
        let recognition_result = speech.transcribe(audio, mime_type, language).await;
        let (status, error_code) = match &recognition_result {
            Ok(_) => ("success", None),
            Err(error) => ("failed", Some(Self::speech_error_code(error).to_owned())),
        };
        let _ = self
            .sessions
            .record_provider_call(&ProviderCallRecord {
                user_id: Some(user_id.clone()),
                session_id: Some(session_id.clone()),
                call_type: "asr".into(),
                provider: speech.name().into(),
                model: Some(
                    std::env::var("KIKI_ASR_MODEL").unwrap_or_else(|_| "qwen3-asr-flash".into()),
                ),
                status: status.into(),
                latency_ms: started.elapsed().as_millis() as u64,
                input_tokens: 0,
                output_tokens: 0,
                audio_duration_ms: duration_ms,
                synthesized_characters: 0,
                cache_hit: false,
                error_code,
            })
            .await;
        let recognition = match recognition_result {
            Ok(value) => value,
            Err(
                SpeechProviderError::NotConfigured
                | SpeechProviderError::QuotaExceeded
                | SpeechProviderError::Timeout
                | SpeechProviderError::Provider(_),
            ) => return Ok(Self::degraded_voice(current.clone())),
            Err(SpeechProviderError::InvalidInput(message)) => {
                return Err(DomainError::Validation(message));
            }
        };
        let normalized = Self::normalize_answer(&recognition.transcript);
        let is_target = normalized == Self::normalize_answer(&target.chinese)
            || target
                .english
                .as_deref()
                .is_some_and(|english| normalized == Self::normalize_answer(english));
        let is_other_known = catalog.items.iter().any(|item| {
            item.id != target.id
                && (normalized == Self::normalize_answer(&item.chinese)
                    || item
                        .english
                        .as_deref()
                        .is_some_and(|english| normalized == Self::normalize_answer(english)))
        });
        let (model_classification, used_model) = if !is_target && !is_other_known {
            self.classify_ambiguous_answer(
                &session,
                &recognition.transcript,
                target,
                &catalog.items,
            )
            .await
        } else {
            (AnswerClassification::Uncertain, false)
        };
        let (event_type, answer) =
            if is_target || model_classification == AnswerClassification::Target {
                (LearningEventType::SpeechCorrect, "correct")
            } else if is_other_known || model_classification == AnswerClassification::Other {
                (LearningEventType::SpeechIncorrect, "incorrect")
            } else {
                (LearningEventType::SpeechUncertain, "uncertain")
            };
        let result = self
            .submit_event(SubmitAiVoiceEventCommand {
                user_id,
                session_id,
                idempotency_key,
                action_id,
                event_type,
                item_id: Some(target.id.clone()),
                hint_count: 0,
                client_occurred_at: None,
                consume_voice_call: true,
                consume_model_call: used_model,
            })
            .await?;
        Ok(SubmitAiVoiceAnswerResult {
            transcript: recognition.transcript,
            confidence: None,
            answer: answer.into(),
            action: result.action,
            mastery_score: result.mastery_score,
            degraded: false,
        })
    }

    async fn classify_ambiguous_answer(
        &self,
        session: &AiVoiceSessionState,
        transcript: &str,
        target: &crate::core::use_cases::CardTeachingItem,
        items: &[crate::core::use_cases::CardTeachingItem],
    ) -> (AnswerClassification, bool) {
        let Some(model) = &self.language_model else {
            return (AnswerClassification::Uncertain, false);
        };
        if session.budget.model_calls >= session.budget.max_model_calls {
            return (AnswerClassification::Uncertain, false);
        }
        let user_usage = self
            .sessions
            .provider_daily_usage(Some(&session.user_id), "llm")
            .await;
        let global_usage = self.sessions.provider_daily_usage(None, "llm").await;
        if !matches!((user_usage, global_usage), (Ok(user), Ok(global))
            if user.calls < Self::daily_limit("KIKI_AI_VOICE_USER_LLM_CALLS", 20) as u32
                && global.calls < Self::daily_limit("KIKI_AI_VOICE_GLOBAL_LLM_CALLS", 200) as u32)
        {
            return (AnswerClassification::Uncertain, false);
        }
        let other_answers = items
            .iter()
            .filter(|item| item.id != target.id)
            .flat_map(|item| [Some(item.chinese.clone()), item.english.clone()])
            .flatten()
            .take(16)
            .collect::<Vec<_>>();
        let started = Instant::now();
        let decision = model
            .classify_answer(
                transcript,
                &target.chinese,
                target.english.as_deref(),
                &other_answers,
            )
            .await;
        let (status, input_tokens, output_tokens, error_code) = match &decision {
            Ok(value) => ("success", value.input_tokens, value.output_tokens, None),
            Err(error) => ("failed", 0, 0, Some(error.to_string())),
        };
        let _ = self
            .sessions
            .record_provider_call(&ProviderCallRecord {
                user_id: Some(session.user_id.clone()),
                session_id: Some(session.id.clone()),
                call_type: "llm".into(),
                provider: model.name().into(),
                model: Some(model.model().into()),
                status: status.into(),
                latency_ms: started.elapsed().as_millis() as u64,
                input_tokens,
                output_tokens,
                audio_duration_ms: 0,
                synthesized_characters: 0,
                cache_hit: false,
                error_code,
            })
            .await;
        (
            decision
                .map(|value| value.classification)
                .unwrap_or(AnswerClassification::Uncertain),
            true,
        )
    }

    fn degraded_voice(mut action: TeachingAction) -> SubmitAiVoiceAnswerResult {
        action.text = "Kiki 暂时没听清，你可以再说一次，或者跳过这一题。".into();
        action.fallback = true;
        SubmitAiVoiceAnswerResult {
            transcript: String::new(),
            confidence: None,
            answer: "uncertain".into(),
            action,
            mastery_score: None,
            degraded: true,
        }
    }

    fn normalize_answer(value: &str) -> String {
        value
            .chars()
            .filter(|character| character.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    }

    fn daily_limit(name: &str, default: u64) -> u64 {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
            .filter(|value| *value > 0)
            .unwrap_or(default)
    }

    fn speech_error_code(error: &SpeechProviderError) -> &'static str {
        match error {
            SpeechProviderError::NotConfigured => "not_configured",
            SpeechProviderError::InvalidInput(_) => "invalid_input",
            SpeechProviderError::QuotaExceeded => "quota_exceeded",
            SpeechProviderError::Timeout => "timeout",
            SpeechProviderError::Provider(_) => "provider_error",
        }
    }

    async fn enrich_action_audio(
        &self,
        user_id: &str,
        session_id: Option<&str>,
        language: PreferredLanguage,
        action: &mut TeachingAction,
    ) {
        let language = match language {
            PreferredLanguage::Zh => Some("zh"),
            PreferredLanguage::En => Some("en"),
            PreferredLanguage::Bilingual => None,
        };
        action.audio_url = self
            .kiki_speech
            .synthesize(user_id, session_id, &action.text, language)
            .await;
    }

    pub async fn finish_session(
        &self,
        user_id: &str,
        session_id: &str,
        completed: bool,
    ) -> Result<FinishAiVoiceSessionResult> {
        let session = self.get_session(user_id, session_id).await?;
        let status = if completed {
            AiVoiceStatus::Completed
        } else {
            AiVoiceStatus::Cancelled
        };
        let summary = json!({
            "completed": completed,
            "model_calls": session.budget.model_calls,
            "voice_calls": session.budget.voice_calls,
        });
        let status = self
            .sessions
            .finish_session(session_id, user_id, status, &json!({"completed":completed}))
            .await?;
        let closing_text = if completed {
            "今天学得真棒，我们完成啦！下次再和 Kiki 一起学。"
        } else {
            "今天先学到这里，下次 Kiki 再陪你继续。"
        }
        .to_owned();
        let language = match session.preferred_language {
            PreferredLanguage::Zh => Some("zh"),
            PreferredLanguage::En => Some("en"),
            PreferredLanguage::Bilingual => None,
        };
        let closing_audio_url = self
            .kiki_speech
            .synthesize(user_id, Some(session_id), &closing_text, language)
            .await;
        Ok(FinishAiVoiceSessionResult {
            status,
            summary,
            stars: 0,
            closing_text,
            closing_audio_url,
        })
    }

    fn event_result(event: LearningEventType) -> &'static str {
        match event {
            LearningEventType::TapCorrect | LearningEventType::SpeechCorrect => "correct",
            LearningEventType::TapWrong | LearningEventType::SpeechIncorrect => "incorrect",
            LearningEventType::TapEmpty | LearningEventType::SpeechUncertain => "uncertain",
            LearningEventType::StrokeViewed | LearningEventType::WritingStarted => "completed",
            LearningEventType::Skip => "skipped",
        }
    }

    fn memory_outcome(event: LearningEventType, hints: u32) -> Option<MemoryOutcome> {
        match event {
            LearningEventType::TapCorrect if hints == 0 => Some(MemoryOutcome::IndependentCorrect),
            LearningEventType::TapCorrect => Some(MemoryOutcome::Prompted),
            LearningEventType::TapWrong | LearningEventType::SpeechIncorrect => {
                Some(MemoryOutcome::Incorrect)
            }
            LearningEventType::SpeechCorrect => Some(MemoryOutcome::Spoke),
            LearningEventType::StrokeViewed => Some(MemoryOutcome::StrokeViewed),
            LearningEventType::WritingStarted => Some(MemoryOutcome::Writing),
            LearningEventType::TapEmpty
            | LearningEventType::SpeechUncertain
            | LearningEventType::Skip => None,
        }
    }
}
