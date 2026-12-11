import 'package:flutter_test/flutter_test.dart';
import 'package:kikichain/domain/entities/ai_voice.dart';
import 'package:kikichain/domain/entities/interactive_region.dart';

void main() {
  test('parses a server teaching action without provider-specific fields', () {
    final action = AiVoiceAction.fromJson({
      'action_id': 'action-2',
      'sequence': 2,
      'type': 'ask_speak',
      'target_item_id': 'apple',
      'text': '跟 Kiki 读一遍：苹果。',
      'audio_url': 'https://example.com/kiki.mp3',
      'allowed_events': ['speech_correct', 'speech_uncertain'],
      'fallback': false,
    });

    expect(action.type, 'ask_speak');
    expect(action.targetItemId, 'apple');
    expect(action.allowedEvents, contains('speech_correct'));
  });

  test('grouped image regions preserve the parent teaching item id', () {
    final regions = InteractiveRegion.parseItemsData([
      {
        'id': 'apple',
        'text': '苹果',
        'regions': [
          {
            'id': 'apple_picture',
            'coordinate': [
              {'x': 10, 'y': 20},
              {'x': 30, 'y': 40},
            ],
          },
        ],
      },
    ]);

    expect(regions.single.id, 'apple_picture');
    expect(regions.single.learningItemId, 'apple');
  });
}
