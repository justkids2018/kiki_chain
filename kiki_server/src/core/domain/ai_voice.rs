//! AI Voice 教学会话的纯领域规则。

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::core::errors::DomainError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiVoiceStatus {
    Active,
    Completed,
    Expired,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreferredLanguage {
    Zh,
    En,
    Bilingual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntrySource {
    Recommendation,
    VoiceSearch,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeachingActionType {
    AskTap,
    AskSpeak,
    ShowWord,
    PlayAudio,
    PlayStroke,
    Highlight,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LearningEventType {
    TapCorrect,
    TapWrong,
    TapEmpty,
    SpeechCorrect,
    SpeechIncorrect,
    SpeechUncertain,
    StrokeViewed,
    WritingStarted,
    Skip,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeachingAction {
    pub action_id: String,
    pub sequence: u32,
    #[serde(rename = "type")]
    pub action_type: TeachingActionType,
    pub target_item_id: Option<String>,
    pub text: String,
    pub audio_url: Option<String>,
    pub allowed_events: HashSet<LearningEventType>,
    pub fallback: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CardCapabilities {
    pub hotspot_item_ids: HashSet<String>,
    pub stroke_item_ids: HashSet<String>,
    pub audio_item_ids: HashSet<String>,
}

impl CardCapabilities {
    fn supports(&self, action: TeachingActionType, item_id: &str) -> bool {
        match action {
            TeachingActionType::AskTap | TeachingActionType::Highlight => {
                self.hotspot_item_ids.contains(item_id)
            }
            TeachingActionType::PlayStroke => self.stroke_item_ids.contains(item_id),
            TeachingActionType::PlayAudio => self.audio_item_ids.contains(item_id),
            TeachingActionType::AskSpeak | TeachingActionType::ShowWord => {
                self.hotspot_item_ids.contains(item_id)
            }
            TeachingActionType::Complete => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionBudget {
    pub model_calls: u8,
    pub voice_calls: u8,
    pub max_model_calls: u8,
    pub max_voice_calls: u8,
}

impl Default for SessionBudget {
    fn default() -> Self {
        Self {
            model_calls: 0,
            voice_calls: 0,
            max_model_calls: 3,
            max_voice_calls: 5,
        }
    }
}

impl SessionBudget {
    pub fn consume_model_call(&mut self) -> Result<(), DomainError> {
        if self.model_calls >= self.max_model_calls {
            return Err(DomainError::Validation(
                "AI model call budget exhausted".into(),
            ));
        }
        self.model_calls += 1;
        Ok(())
    }

    pub fn consume_voice_call(&mut self) -> Result<(), DomainError> {
        if self.voice_calls >= self.max_voice_calls {
            return Err(DomainError::Validation(
                "AI voice call budget exhausted".into(),
            ));
        }
        self.voice_calls += 1;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryOutcome {
    IndependentCorrect,
    Prompted,
    Incorrect,
    Spoke,
    StrokeViewed,
    Writing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearningMemory {
    pub user_id: String,
    pub scene_id: String,
    pub item_id: String,
    pub independent_correct_count: u32,
    pub prompted_count: u32,
    pub incorrect_count: u32,
    pub speak_count: u32,
    pub stroke_view_count: u32,
    pub writing_count: u32,
    pub mastery_score: u8,
    pub last_result: Option<MemoryOutcome>,
    pub last_learned_at: Option<DateTime<Utc>>,
    pub next_review_at: Option<DateTime<Utc>>,
}

impl LearningMemory {
    pub fn new(user_id: String, scene_id: String, item_id: String) -> Self {
        Self {
            user_id,
            scene_id,
            item_id,
            independent_correct_count: 0,
            prompted_count: 0,
            incorrect_count: 0,
            speak_count: 0,
            stroke_view_count: 0,
            writing_count: 0,
            mastery_score: 0,
            last_result: None,
            last_learned_at: None,
            next_review_at: None,
        }
    }

    pub fn apply(&mut self, outcome: MemoryOutcome, now: DateTime<Utc>) {
        let delta = match outcome {
            MemoryOutcome::IndependentCorrect => {
                self.independent_correct_count += 1;
                12
            }
            MemoryOutcome::Prompted => {
                self.prompted_count += 1;
                6
            }
            MemoryOutcome::Incorrect => {
                self.incorrect_count += 1;
                -8
            }
            MemoryOutcome::Spoke => {
                self.speak_count += 1;
                4
            }
            MemoryOutcome::StrokeViewed => {
                self.stroke_view_count += 1;
                3
            }
            MemoryOutcome::Writing => {
                self.writing_count += 1;
                4
            }
        };
        self.mastery_score = (self.mastery_score as i16 + delta).clamp(0, 100) as u8;
        let review_days = match self.mastery_score {
            0..=24 => 1,
            25..=49 => 3,
            50..=74 => 7,
            _ => 14,
        };
        self.last_result = Some(outcome);
        self.last_learned_at = Some(now);
        self.next_review_at = Some(now + chrono::Duration::days(review_days));
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiVoiceSessionState {
    pub id: String,
    pub user_id: String,
    pub status: AiVoiceStatus,
    pub scene_id: String,
    pub entry_source: EntrySource,
    pub preferred_language: PreferredLanguage,
    pub current_action: Option<TeachingAction>,
    pub next_sequence: u32,
    pub budget: SessionBudget,
    pub expires_at: DateTime<Utc>,
}

impl AiVoiceSessionState {
    pub fn set_action(
        &mut self,
        action: TeachingAction,
        capabilities: &CardCapabilities,
    ) -> Result<(), DomainError> {
        self.ensure_active()?;
        if action.sequence != self.next_sequence {
            return Err(DomainError::Validation("invalid action sequence".into()));
        }
        if action.action_type != TeachingActionType::Complete {
            let item_id = action.target_item_id.as_deref().ok_or_else(|| {
                DomainError::Validation("teaching action requires target_item_id".into())
            })?;
            if !capabilities.supports(action.action_type, item_id) {
                return Err(DomainError::Validation(
                    "teaching action is unsupported by this card".into(),
                ));
            }
        }
        self.next_sequence += 1;
        self.current_action = Some(action);
        Ok(())
    }

    pub fn accept_event(
        &self,
        action_id: &str,
        event: LearningEventType,
    ) -> Result<(), DomainError> {
        self.ensure_active()?;
        let action = self.current_action.as_ref().ok_or_else(|| {
            DomainError::Validation("session has no active teaching action".into())
        })?;
        if action.action_id != action_id || !action.allowed_events.contains(&event) {
            return Err(DomainError::Validation(
                "event is not allowed for the active teaching action".into(),
            ));
        }
        Ok(())
    }

    fn ensure_active(&self) -> Result<(), DomainError> {
        if self.status != AiVoiceStatus::Active {
            return Err(DomainError::Validation(
                "AI voice session is not active".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> AiVoiceSessionState {
        AiVoiceSessionState {
            id: "s1".into(),
            user_id: "u1".into(),
            status: AiVoiceStatus::Active,
            scene_id: "scene-7".into(),
            entry_source: EntrySource::Manual,
            preferred_language: PreferredLanguage::Bilingual,
            current_action: None,
            next_sequence: 1,
            budget: SessionBudget::default(),
            expires_at: Utc::now() + chrono::Duration::minutes(30),
        }
    }

    #[test]
    fn accepts_supported_action_and_matching_event() {
        let mut state = session();
        let caps = CardCapabilities {
            hotspot_item_ids: HashSet::from(["apple".into()]),
            ..Default::default()
        };
        let action = TeachingAction {
            action_id: "a1".into(),
            sequence: 1,
            action_type: TeachingActionType::AskTap,
            target_item_id: Some("apple".into()),
            text: "请找到苹果".into(),
            audio_url: None,
            allowed_events: HashSet::from([LearningEventType::TapCorrect]),
            fallback: true,
        };
        state.set_action(action, &caps).unwrap();
        state
            .accept_event("a1", LearningEventType::TapCorrect)
            .unwrap();
    }

    #[test]
    fn rejects_unsupported_or_stale_input() {
        let mut state = session();
        let stroke = TeachingAction {
            action_id: "a1".into(),
            sequence: 1,
            action_type: TeachingActionType::PlayStroke,
            target_item_id: Some("apple".into()),
            text: "看看笔顺".into(),
            audio_url: None,
            allowed_events: HashSet::new(),
            fallback: true,
        };
        assert!(state
            .set_action(stroke, &CardCapabilities::default())
            .is_err());

        let tap = TeachingAction {
            action_id: "a2".into(),
            sequence: 1,
            action_type: TeachingActionType::AskTap,
            target_item_id: Some("apple".into()),
            text: "请找到苹果".into(),
            audio_url: None,
            allowed_events: HashSet::from([LearningEventType::TapCorrect]),
            fallback: true,
        };
        let caps = CardCapabilities {
            hotspot_item_ids: HashSet::from(["apple".into()]),
            ..Default::default()
        };
        state.set_action(tap, &caps).unwrap();
        assert!(state
            .accept_event("old", LearningEventType::TapCorrect)
            .is_err());
        assert!(state.accept_event("a2", LearningEventType::Skip).is_err());
    }

    #[test]
    fn enforces_provider_call_budgets() {
        let mut budget = SessionBudget {
            max_model_calls: 1,
            max_voice_calls: 1,
            ..Default::default()
        };
        budget.consume_model_call().unwrap();
        budget.consume_voice_call().unwrap();
        assert!(budget.consume_model_call().is_err());
        assert!(budget.consume_voice_call().is_err());
    }

    #[test]
    fn memory_is_bounded_and_schedules_review() {
        let now = Utc::now();
        let mut memory = LearningMemory::new("u1".into(), "s1".into(), "apple".into());
        memory.apply(MemoryOutcome::Incorrect, now);
        assert_eq!(memory.mastery_score, 0);
        assert_eq!(memory.next_review_at, Some(now + chrono::Duration::days(1)));
        for _ in 0..10 {
            memory.apply(MemoryOutcome::IndependentCorrect, now);
        }
        assert_eq!(memory.mastery_score, 100);
        assert_eq!(
            memory.next_review_at,
            Some(now + chrono::Duration::days(14))
        );
    }
}
