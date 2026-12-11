import 'scene.dart';

class AiVoiceAction {
  const AiVoiceAction({
    required this.id,
    required this.sequence,
    required this.type,
    required this.text,
    required this.allowedEvents,
    this.targetItemId,
    this.audioUrl,
    this.fallback = false,
  });

  final String id;
  final int sequence;
  final String type;
  final String? targetItemId;
  final String text;
  final String? audioUrl;
  final Set<String> allowedEvents;
  final bool fallback;

  factory AiVoiceAction.fromJson(Map<String, dynamic> json) => AiVoiceAction(
        id: json['action_id']?.toString() ?? '',
        sequence: (json['sequence'] as num?)?.toInt() ?? 0,
        type: json['type']?.toString() ?? '',
        targetItemId: json['target_item_id']?.toString(),
        text: json['text']?.toString() ?? '',
        audioUrl: json['audio_url']?.toString(),
        allowedEvents: ((json['allowed_events'] as List?) ?? const [])
            .map((value) => value.toString())
            .toSet(),
        fallback: json['fallback'] == true,
      );
}

class AiVoiceRecommendation {
  const AiVoiceRecommendation({
    required this.enabled,
    required this.reason,
    required this.greetingText,
    required this.mode,
    this.scene,
    this.greetingAudioUrl,
  });

  final bool enabled;
  final Scene? scene;
  final String reason;
  final String greetingText;
  final String? greetingAudioUrl;
  final String mode;

  factory AiVoiceRecommendation.fromJson(Map<String, dynamic> json) =>
      AiVoiceRecommendation(
        enabled: json['enabled'] == true,
        scene: json['scene'] is Map
            ? Scene.fromJson(Map<String, dynamic>.from(json['scene'] as Map))
            : null,
        reason: json['reason']?.toString() ?? '',
        greetingText: json['greeting_text']?.toString() ?? '',
        greetingAudioUrl: json['greeting_audio_url']?.toString(),
        mode: json['mode']?.toString() ?? 'disabled',
      );
}

class AiVoiceSession {
  const AiVoiceSession({
    required this.id,
    required this.sceneId,
    required this.status,
    this.action,
  });

  final String id;
  final String sceneId;
  final String status;
  final AiVoiceAction? action;

  factory AiVoiceSession.fromJson(Map<String, dynamic> json) => AiVoiceSession(
        id: json['session_id']?.toString() ?? '',
        sceneId: json['scene_id']?.toString() ?? '',
        status: json['status']?.toString() ?? '',
        action: json['action'] is Map
            ? AiVoiceAction.fromJson(
                Map<String, dynamic>.from(json['action'] as Map))
            : null,
      );
}

class AiVoiceFinish {
  const AiVoiceFinish({required this.closingText, this.closingAudioUrl});

  final String closingText;
  final String? closingAudioUrl;

  factory AiVoiceFinish.fromJson(Map<String, dynamic> json) => AiVoiceFinish(
        closingText: json['closing_text']?.toString() ?? '',
        closingAudioUrl: json['closing_audio_url']?.toString(),
      );
}
