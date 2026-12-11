use std::collections::HashSet;

use crate::core::domain::ai_voice::{LearningEventType, TeachingAction, TeachingActionType};
use crate::core::errors::{DomainError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardTeachingItem {
    pub id: String,
    pub chinese: String,
    pub english: Option<String>,
    pub audio_url: Option<String>,
    pub has_hotspot: bool,
    pub has_stroke: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannerDecision {
    pub action: TeachingAction,
    /// 仅语义不确定时开启；模型只负责理解，不得决定奖励或热点结果。
    pub needs_language_model: bool,
}

#[derive(Debug, Default)]
pub struct DeterministicTeachingPlanner;

impl DeterministicTeachingPlanner {
    pub fn first_action(
        &self,
        items: &[CardTeachingItem],
        sequence: u32,
    ) -> Result<PlannerDecision> {
        let item = items
            .iter()
            .find(|item| item.has_hotspot)
            .ok_or_else(|| DomainError::Validation("card has no teachable hotspot".into()))?;
        Ok(self.ask_tap(item, sequence, false))
    }

    pub fn next_action(
        &self,
        items: &[CardTeachingItem],
        current_item_id: &str,
        event: LearningEventType,
        sequence: u32,
    ) -> Result<PlannerDecision> {
        let index = items
            .iter()
            .position(|item| item.id == current_item_id)
            .ok_or_else(|| DomainError::NotFound("teaching item not found".into()))?;
        let item = &items[index];
        match event {
            LearningEventType::TapWrong | LearningEventType::TapEmpty => {
                Ok(self.ask_tap(item, sequence, true))
            }
            LearningEventType::SpeechUncertain => Ok(PlannerDecision {
                action: self.ask_speak(item, sequence, true),
                needs_language_model: true,
            }),
            LearningEventType::TapCorrect => Ok(self.practice_or_advance(items, index, sequence)),
            LearningEventType::SpeechCorrect
            | LearningEventType::SpeechIncorrect
            | LearningEventType::Skip => Ok(self.advance(items, index, sequence)),
            LearningEventType::StrokeViewed | LearningEventType::WritingStarted => {
                Ok(self.audio_or_advance(items, index, sequence))
            }
        }
    }

    fn practice_or_advance(
        &self,
        items: &[CardTeachingItem],
        index: usize,
        sequence: u32,
    ) -> PlannerDecision {
        let item = &items[index];
        if item.has_stroke {
            return self.action(
                item,
                sequence,
                TeachingActionType::PlayStroke,
                "答对啦！我们来看一看它的笔顺。",
                [LearningEventType::StrokeViewed, LearningEventType::Skip],
            );
        }
        self.audio_or_advance(items, index, sequence)
    }

    fn audio_or_advance(
        &self,
        items: &[CardTeachingItem],
        index: usize,
        sequence: u32,
    ) -> PlannerDecision {
        let item = &items[index];
        if item.audio_url.is_some() {
            return self.action(
                item,
                sequence,
                TeachingActionType::AskSpeak,
                &format!("跟 Kiki 读一遍：{}。", item.chinese),
                [
                    LearningEventType::SpeechCorrect,
                    LearningEventType::SpeechIncorrect,
                    LearningEventType::SpeechUncertain,
                    LearningEventType::Skip,
                ],
            );
        }
        self.advance(items, index, sequence)
    }

    fn advance(&self, items: &[CardTeachingItem], index: usize, sequence: u32) -> PlannerDecision {
        if let Some(next) = items[index + 1..].iter().find(|next| next.has_hotspot) {
            return self.ask_tap(next, sequence, false);
        }
        PlannerDecision {
            action: TeachingAction {
                action_id: format!("action-{sequence}"),
                sequence,
                action_type: TeachingActionType::Complete,
                target_item_id: None,
                text: "今天学得真棒！我们完成啦。".into(),
                audio_url: None,
                allowed_events: HashSet::new(),
                fallback: true,
            },
            needs_language_model: false,
        }
    }

    fn ask_tap(&self, item: &CardTeachingItem, sequence: u32, hint: bool) -> PlannerDecision {
        let text = if hint {
            format!("再试一次，找找图片里的{}。", item.chinese)
        } else {
            format!("你知道{}在哪里吗？点一点它。", item.chinese)
        };
        self.action(
            item,
            sequence,
            TeachingActionType::AskTap,
            &text,
            [
                LearningEventType::TapCorrect,
                LearningEventType::TapWrong,
                LearningEventType::TapEmpty,
                LearningEventType::Skip,
            ],
        )
    }

    fn ask_speak(&self, item: &CardTeachingItem, sequence: u32, hint: bool) -> TeachingAction {
        self.action(
            item,
            sequence,
            TeachingActionType::AskSpeak,
            if hint {
                "Kiki 没听清，请再说一次。"
            } else {
                "请读一遍。"
            },
            [
                LearningEventType::SpeechCorrect,
                LearningEventType::SpeechIncorrect,
                LearningEventType::SpeechUncertain,
                LearningEventType::Skip,
            ],
        )
        .action
    }

    fn action<const N: usize>(
        &self,
        item: &CardTeachingItem,
        sequence: u32,
        action_type: TeachingActionType,
        text: &str,
        events: [LearningEventType; N],
    ) -> PlannerDecision {
        PlannerDecision {
            action: TeachingAction {
                action_id: format!("action-{sequence}"),
                sequence,
                action_type,
                target_item_id: Some(item.id.clone()),
                text: text.into(),
                // 该字段是 Kiki 的整句提示音频，不复用词条标准发音。
                audio_url: None,
                allowed_events: HashSet::from(events),
                fallback: true,
            },
            needs_language_model: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<CardTeachingItem> {
        vec![
            CardTeachingItem {
                id: "apple".into(),
                chinese: "苹果".into(),
                english: Some("apple".into()),
                audio_url: Some("https://audio/apple.mp3".into()),
                has_hotspot: true,
                has_stroke: true,
            },
            CardTeachingItem {
                id: "rice".into(),
                chinese: "米饭".into(),
                english: Some("rice".into()),
                audio_url: None,
                has_hotspot: true,
                has_stroke: false,
            },
        ]
    }

    #[test]
    fn follows_tap_stroke_speak_then_next_item() {
        let planner = DeterministicTeachingPlanner;
        assert_eq!(
            planner
                .first_action(&items(), 1)
                .unwrap()
                .action
                .action_type,
            TeachingActionType::AskTap
        );
        assert_eq!(
            planner
                .next_action(&items(), "apple", LearningEventType::TapCorrect, 2)
                .unwrap()
                .action
                .action_type,
            TeachingActionType::PlayStroke
        );
        assert_eq!(
            planner
                .next_action(&items(), "apple", LearningEventType::StrokeViewed, 3)
                .unwrap()
                .action
                .action_type,
            TeachingActionType::AskSpeak
        );
        assert_eq!(
            planner
                .next_action(&items(), "apple", LearningEventType::SpeechCorrect, 4)
                .unwrap()
                .action
                .target_item_id
                .as_deref(),
            Some("rice")
        );
    }

    #[test]
    fn uses_model_only_for_uncertain_speech() {
        let planner = DeterministicTeachingPlanner;
        let decision = planner
            .next_action(&items(), "apple", LearningEventType::SpeechUncertain, 2)
            .unwrap();
        assert!(decision.needs_language_model);
        assert!(decision.action.fallback);
    }
}
