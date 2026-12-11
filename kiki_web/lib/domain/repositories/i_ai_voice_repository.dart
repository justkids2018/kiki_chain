import '../entities/ai_voice.dart';

abstract class IAiVoiceRepository {
  Future<AiVoiceRecommendation> getRecommendation({String? excludeSceneId});
  Future<AiVoiceSession> createSession(String sceneId, String entry);
  Future<AiVoiceAction?> submitEvent({
    required String sessionId,
    required String actionId,
    required String eventType,
    String? itemId,
  });
  Future<AiVoiceAction?> submitVoice({
    required String sessionId,
    required String actionId,
    required String audioPath,
    required int durationMs,
  });
  Future<AiVoiceFinish> finishSession(String sessionId, String reason);
}
