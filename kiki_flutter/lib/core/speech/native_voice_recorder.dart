import 'package:flutter/services.dart';

class NativeVoiceRecorder {
  static const _channel = MethodChannel('com.just.kiki/voice_recorder');

  Future<void> start() async {
    await _channel.invokeMethod<void>('start');
  }

  Future<String?> stop() => _channel.invokeMethod<String>('stop');

  Future<void> cancel() async {
    await _channel.invokeMethod<void>('cancel');
  }
}
