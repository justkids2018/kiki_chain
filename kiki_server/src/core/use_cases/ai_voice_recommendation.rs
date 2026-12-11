use std::sync::Arc;

use crate::core::entities::Scene;
use crate::core::errors::Result;
use crate::core::ports::{AiVoiceRepository, SceneRepository};
use crate::core::use_cases::{CardTeachingParser, KikiSpeechService};

#[derive(Debug)]
pub struct AiVoiceRecommendation {
    pub enabled: bool,
    pub scene: Option<Scene>,
    pub reason: String,
    pub greeting_text: String,
    pub greeting_audio_url: Option<String>,
    pub mode: &'static str,
}

pub struct AiVoiceRecommendationUseCase {
    memories: Arc<dyn AiVoiceRepository>,
    scenes: Arc<dyn SceneRepository>,
    parser: CardTeachingParser,
    speech: Arc<KikiSpeechService>,
}

impl AiVoiceRecommendationUseCase {
    pub fn new(
        memories: Arc<dyn AiVoiceRepository>,
        scenes: Arc<dyn SceneRepository>,
        speech: Arc<KikiSpeechService>,
    ) -> Self {
        Self {
            memories,
            scenes,
            parser: CardTeachingParser,
            speech,
        }
    }

    pub async fn execute(
        &self,
        user_id: &str,
        exclude_scene_id: Option<&str>,
    ) -> Result<AiVoiceRecommendation> {
        for memory in self.memories.find_due_memories(user_id, 10).await? {
            if exclude_scene_id == Some(memory.scene_id.as_str()) {
                continue;
            }
            if let Some(detail) = self.scenes.find_scene_detail(&memory.scene_id).await? {
                if detail.scene.is_visible && self.parser.parse(&detail.items).is_ok() {
                    return Ok(self
                        .response(
                            user_id,
                            Some(detail.scene),
                            format!("复习一下还不熟悉的“{}”", memory.item_id),
                        )
                        .await);
                }
            }
        }

        for scene in self.scenes.find_recommendations(10).await? {
            if exclude_scene_id == Some(scene.id.as_str()) {
                continue;
            }
            if let Some(detail) = self.scenes.find_scene_detail(&scene.id).await? {
                if self.parser.parse(&detail.items).is_ok() {
                    return Ok(self
                        .response(user_id, Some(scene), "为你选了一张有趣的学习卡".into())
                        .await);
                }
            }
        }
        Ok(self
            .response(user_id, None, "暂时没有合适的语音学习卡".into())
            .await)
    }

    async fn response(
        &self,
        user_id: &str,
        scene: Option<Scene>,
        reason: String,
    ) -> AiVoiceRecommendation {
        let greeting_text = match &scene {
            Some(scene) => format!("嗨，我是 Kiki！我们一起学习“{}”吧？", scene.name),
            None => "嗨，我是 Kiki！你可以自己选一张喜欢的卡片。".into(),
        };
        let greeting_audio_url = self
            .speech
            .synthesize(user_id, None, &greeting_text, None)
            .await;
        AiVoiceRecommendation {
            enabled: true,
            scene,
            reason,
            greeting_text,
            greeting_audio_url,
            mode: "rules",
        }
    }
}
