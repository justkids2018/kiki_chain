import 'package:dio/dio.dart';

import '../../../core/constants/api_endpoints.dart';
import '../../../core/network/http_client.dart';

class AiVoiceApiService {
  AiVoiceApiService(this._httpClient);

  final HttpClient _httpClient;

  Future<Map<String, dynamic>> recommendation({String? excludeSceneId}) =>
      _httpClient.get(
        ApiEndpoints.aiVoiceRecommendation,
        queryParameters: {
          if (excludeSceneId != null) 'exclude_scene_id': excludeSceneId,
        },
      );

  Future<Map<String, dynamic>> createSession(
    String sceneId,
    String entry,
    String key,
  ) =>
      _httpClient.post(
        ApiEndpoints.aiVoiceSessions,
        data: {
          'scene_id': sceneId,
          'entry': entry,
          'preferred_language': 'bilingual',
        },
        options: Options(headers: {'Idempotency-Key': key}),
      );

  Future<Map<String, dynamic>> submitEvent(
    String sessionId,
    Map<String, dynamic> event,
    String key,
  ) =>
      _httpClient.post(
        ApiEndpoints.aiVoiceEvents(sessionId),
        data: event,
        options: Options(headers: {'Idempotency-Key': key}),
      );

  Future<Map<String, dynamic>> submitVoice(
    String sessionId,
    String actionId,
    String audioPath,
    int durationMs,
    String key,
  ) async {
    final form = FormData.fromMap({
      'audio': await MultipartFile.fromFile(audioPath, filename: 'answer.m4a'),
      'action_id': actionId,
      'duration_ms': durationMs,
      'format': 'm4a',
    });
    return _httpClient.upload(
      ApiEndpoints.aiVoiceVoice(sessionId),
      form,
      options: Options(headers: {'Idempotency-Key': key}),
    );
  }

  Future<Map<String, dynamic>> finish(
    String sessionId,
    String reason,
    String key,
  ) =>
      _httpClient.post(
        ApiEndpoints.aiVoiceFinish(sessionId),
        data: {'reason': reason},
        options: Options(headers: {'Idempotency-Key': key}),
      );
}
