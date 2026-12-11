import 'package:flutter/material.dart';
import 'package:get/get.dart';

import '../controllers/ai_voice_controller.dart';

class KikiVoiceAssistant extends StatelessWidget {
  const KikiVoiceAssistant({super.key, this.inCard = false});

  final bool inCard;

  @override
  Widget build(BuildContext context) {
    if (!Get.isRegistered<AiVoiceController>()) {
      return const SizedBox.shrink();
    }
    final controller = Get.find<AiVoiceController>();
    return Obx(() {
      final text = inCard
          ? controller.action.value?.text
          : controller.recommendation.value?.greetingText;
      if (!controller.isEnabled.value || text == null || text.isEmpty) {
        return const SizedBox.shrink();
      }
      final canSpeak = inCard && controller.action.value?.type == 'ask_speak';
      return Semantics(
        label: text,
        child: Container(
          constraints: const BoxConstraints(maxWidth: 380),
          padding: const EdgeInsets.fromLTRB(12, 10, 12, 10),
          decoration: BoxDecoration(
            color: Colors.white.withOpacity(.96),
            borderRadius: BorderRadius.circular(22),
            border: Border.all(color: const Color(0xFFFFC857), width: 2),
            boxShadow: const [
              BoxShadow(
                  color: Color(0x22000000),
                  blurRadius: 14,
                  offset: Offset(0, 5)),
            ],
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              const CircleAvatar(
                backgroundColor: Color(0xFFFFE49A),
                backgroundImage:
                    AssetImage('assets/images/growth_map/kiki_map.png'),
              ),
              const SizedBox(width: 10),
              Flexible(
                child: Text(
                  text,
                  maxLines: 3,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                      fontSize: 15, fontWeight: FontWeight.w700),
                ),
              ),
              IconButton(
                tooltip: '再听一次',
                onPressed: controller.replayCurrent,
                icon: const Icon(Icons.volume_up_rounded),
              ),
              if (!inCard &&
                  controller.recommendation.value?.scene != null) ...[
                const SizedBox(width: 8),
                FilledButton(
                  onPressed: controller.isLoading.value
                      ? null
                      : controller.openRecommendation,
                  child: const Text('去学习'),
                ),
              ],
              if (canSpeak) ...[
                const SizedBox(width: 8),
                GestureDetector(
                  onLongPressStart: (_) => controller.startRecording(),
                  onLongPressEnd: (_) => controller.stopRecording(),
                  child: CircleAvatar(
                    backgroundColor: controller.isRecording.value
                        ? Colors.redAccent
                        : const Color(0xFF75C9B7),
                    child: Icon(
                      controller.isRecording.value ? Icons.mic : Icons.mic_none,
                      color: Colors.white,
                    ),
                  ),
                ),
              ],
              if (inCard &&
                  controller.action.value?.allowedEvents.contains('skip') ==
                      true)
                TextButton(
                  onPressed: controller.isLoading.value
                      ? null
                      : controller.skipCurrent,
                  child: const Text('跳过'),
                ),
              if (!inCard)
                IconButton(
                  tooltip: '关闭 Kiki',
                  onPressed: controller.dismiss,
                  icon: const Icon(Icons.close_rounded),
                ),
            ],
          ),
        ),
      );
    });
  }
}
