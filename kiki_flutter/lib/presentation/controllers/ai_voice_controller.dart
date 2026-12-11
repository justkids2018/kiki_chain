import 'dart:io';

import 'package:get/get.dart';
import 'package:permission_handler/permission_handler.dart';

import '../../core/constants/app_constants.dart';
import '../../core/di/service_locator.dart';
import '../../core/logging/app_logger.dart';
import '../../core/network/network_client.dart';
import '../../core/speech/cached_remote_audio_service.dart';
import '../../core/speech/native_voice_recorder.dart';
import '../../data/repositories/ai_voice_repository_impl.dart';
import '../../data/services/api/ai_voice_api_service.dart';
import '../../domain/entities/ai_voice.dart';
import '../../domain/entities/interactive_region.dart';
import '../../domain/entities/scene.dart';
import '../../domain/repositories/i_ai_voice_repository.dart';
import 'auth_controller.dart';

class AiVoiceController extends GetxController {
  AiVoiceController({IAiVoiceRepository? repository})
      : _repository = repository ??
            AiVoiceRepositoryImpl(
              AiVoiceApiService(NetworkClient.instance.httpClient),
            );

  final IAiVoiceRepository _repository;
  final CachedRemoteAudioService _audio = CachedRemoteAudioService();
  final NativeVoiceRecorder _recorder = NativeVoiceRecorder();
  final recommendation = Rxn<AiVoiceRecommendation>();
  final action = Rxn<AiVoiceAction>();
  final isLoading = false.obs;
  final isRecording = false.obs;
  final isEnabled = false.obs;
  final errorMessage = RxnString();
  AiVoiceSession? _session;
  DateTime? _recordingStartedAt;

  bool get _isLoggedIn {
    try {
      return Get.find<AuthController>().isLoggedIn;
    } catch (_) {
      return false;
    }
  }

  @override
  void onInit() {
    super.onInit();
    loadRecommendation();
  }

  Future<void> loadRecommendation({String? excludeSceneId}) async {
    if (!_isLoggedIn || isLoading.value) return;
    try {
      isLoading.value = true;
      errorMessage.value = null;
      final value = await _repository.getRecommendation(
        excludeSceneId: excludeSceneId,
      );
      recommendation.value = value;
      isEnabled.value = value.enabled;
      await _play(value.greetingAudioUrl);
    } catch (error, stackTrace) {
      isEnabled.value = false;
      AppLogger.warning('Kiki 首页语音推荐降级', error, stackTrace);
    } finally {
      isLoading.value = false;
    }
  }

  void dismiss() {
    _audio.stop();
    isEnabled.value = false;
  }

  Future<void> replayCurrent() => _play(
        action.value?.audioUrl ?? recommendation.value?.greetingAudioUrl,
      );

  Future<void> skipCurrent() => _submitEvent('skip', action.value?.targetItemId);

  Future<void> openRecommendation() async {
    final selected = recommendation.value?.scene;
    if (selected == null) return;
    try {
      isLoading.value = true;
      final detail = await ServiceLocator.instance.sceneRepository
          .getSceneDetail(selected.id);
      final scene = Scene.fromJson(detail);
      await Get.toNamed<dynamic>(
        AppConstants.routeInteractiveImage,
        arguments: {
          'jsonFile': scene.dataFile,
          'imageItem': null,
          'images': <dynamic>[],
          'scene': scene.toJson(),
          'sceneObject': scene,
          'aiVoice': true,
          'aiVoiceEntry': 'recommendation',
        },
      );
    } catch (error, stackTrace) {
      AppLogger.warning('打开 Kiki 推荐卡片失败', error, stackTrace);
      Get.snackbar('Kiki', '这张卡片暂时打不开，请换一张试试');
    } finally {
      isLoading.value = false;
    }
  }

  Future<void> startCard(String sceneId, {String entry = 'manual'}) async {
    if (!_isLoggedIn || !isEnabled.value || sceneId.isEmpty) return;
    if (_session?.sceneId == sceneId && _session?.status == 'active') return;
    try {
      isLoading.value = true;
      _session = await _repository.createSession(sceneId, entry);
      await _setAction(_session?.action);
    } catch (error, stackTrace) {
      errorMessage.value = 'Kiki 暂时不能说话，仍可正常学习卡片';
      AppLogger.warning('创建 Kiki 教学会话失败', error, stackTrace);
    } finally {
      isLoading.value = false;
    }
  }

  Future<void> handleRegionTap(InteractiveRegion region) async {
    final current = action.value;
    final session = _session;
    if (current == null || session == null || current.type != 'ask_tap') return;
    final correct = current.targetItemId == region.learningItemId;
    await _submitEvent(
      correct ? 'tap_correct' : 'tap_wrong',
      region.learningItemId,
    );
  }

  Future<void> _submitEvent(String eventType, [String? itemId]) async {
    final current = action.value;
    final session = _session;
    if (current == null || session == null || isLoading.value) return;
    AiVoiceAction? next;
    try {
      isLoading.value = true;
      next = await _repository.submitEvent(
        sessionId: session.id,
        actionId: current.id,
        eventType: eventType,
        itemId: itemId,
      );
      await _setAction(next);
    } catch (error, stackTrace) {
      AppLogger.warning('提交 Kiki 教学事件失败', error, stackTrace);
    } finally {
      isLoading.value = false;
    }
    if (next?.type == 'play_stroke') {
      await Future<void>.delayed(const Duration(seconds: 2));
      await _submitEvent('stroke_viewed', next?.targetItemId);
    }
  }

  Future<void> startRecording() async {
    if (action.value?.type != 'ask_speak' || isRecording.value) return;
    if (!await Permission.microphone.request().isGranted) {
      Get.snackbar('需要麦克风权限', '请允许 Hi Kiki 使用麦克风后再试');
      return;
    }
    await _recorder.start();
    _recordingStartedAt = DateTime.now();
    isRecording.value = true;
  }

  Future<void> stopRecording() async {
    if (!isRecording.value) return;
    final current = action.value;
    final session = _session;
    final path = await _recorder.stop();
    final startedAt = _recordingStartedAt;
    isRecording.value = false;
    if (path == null ||
        current == null ||
        session == null ||
        startedAt == null) {
      return;
    }
    final duration =
        DateTime.now().difference(startedAt).inMilliseconds.clamp(1000, 15000);
    try {
      isLoading.value = true;
      final next = await _repository.submitVoice(
        sessionId: session.id,
        actionId: current.id,
        audioPath: path,
        durationMs: duration,
      );
      await _setAction(next);
    } catch (error, stackTrace) {
      AppLogger.warning('Kiki 语音回答失败', error, stackTrace);
      Get.snackbar('Kiki 没听清', '可以再说一次，也可以继续点击卡片学习');
    } finally {
      isLoading.value = false;
      try {
        await File(path).delete();
      } catch (_) {}
    }
  }

  Future<void> cancelRecording() async {
    if (!isRecording.value) return;
    await _recorder.cancel();
    _recordingStartedAt = null;
    isRecording.value = false;
  }

  Future<void> finishCard({String reason = 'user_exit'}) async {
    final session = _session;
    if (session == null) return;
    _session = null;
    action.value = null;
    try {
      final result = await _repository.finishSession(session.id, reason);
      await _play(result.closingAudioUrl);
    } catch (error, stackTrace) {
      AppLogger.warning('结束 Kiki 教学会话失败', error, stackTrace);
    }
  }

  Future<void> _setAction(AiVoiceAction? next) async {
    action.value = next;
    await _play(next?.audioUrl);
    if (next?.type == 'complete') {
      await finishCard(reason: 'completed');
    }
  }

  Future<void> _play(String? url) async {
    if (url == null || url.trim().isEmpty) return;
    await _audio.playUrl(url);
  }

  @override
  void onClose() {
    _recorder.cancel();
    _audio.dispose();
    super.onClose();
  }
}
