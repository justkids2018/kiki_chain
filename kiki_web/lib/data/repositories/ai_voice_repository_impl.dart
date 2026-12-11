import 'package:uuid/uuid.dart';

import '../../domain/entities/ai_voice.dart';
import '../../domain/repositories/i_ai_voice_repository.dart';
import '../services/api/ai_voice_api_service.dart';

class AiVoiceRepositoryImpl implements IAiVoiceRepository {
  AiVoiceRepositoryImpl(this._api);

  final AiVoiceApiService _api;
  static const _uuid = Uuid();

  Map<String, dynamic> _data(Map<String, dynamic> response) {
    if (response['success'] != true || response['data'] is! Map) {
      throw Exception(response['message'] ?? 'Kiki 语音服务暂时不可用');
    }
    return Map<String, dynamic>.from(response['data'] as Map);
  }

  @override
  Future<AiVoiceRecommendation> getRecommendation(
          {String? excludeSceneId}) async =>
      AiVoiceRecommendation.fromJson(
        _data(await _api.recommendation(excludeSceneId: excludeSceneId)),
      );

  @override
  Future<AiVoiceSession> createSession(String sceneId, String entry) async =>
      AiVoiceSession.fromJson(
        _data(await _api.createSession(sceneId, entry, _uuid.v4())),
      );

  @override
  Future<AiVoiceAction?> submitEvent({
    required String sessionId,
    required String actionId,
    required String eventType,
    String? itemId,
  }) async {
    final data = _data(await _api.submitEvent(
      sessionId,
      {
        'action_id': actionId,
        'event_type': eventType,
        if (itemId != null) 'item_id': itemId,
      },
      _uuid.v4(),
    ));
    return data['action'] is Map
        ? AiVoiceAction.fromJson(
            Map<String, dynamic>.from(data['action'] as Map))
        : null;
  }

  @override
  Future<AiVoiceAction?> submitVoice({
    required String sessionId,
    required String actionId,
    required String audioPath,
    required int durationMs,
  }) async {
    final data = _data(await _api.submitVoice(
      sessionId,
      actionId,
      audioPath,
      durationMs,
      _uuid.v4(),
    ));
    return data['action'] is Map
        ? AiVoiceAction.fromJson(
            Map<String, dynamic>.from(data['action'] as Map))
        : null;
  }

  @override
  Future<AiVoiceFinish> finishSession(String sessionId, String reason) async =>
      AiVoiceFinish.fromJson(
        _data(await _api.finish(sessionId, reason, _uuid.v4())),
      );
}
