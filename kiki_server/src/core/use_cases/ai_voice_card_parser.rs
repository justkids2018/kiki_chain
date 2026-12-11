use std::collections::HashSet;

use serde_json::Value;

use crate::core::domain::ai_voice::CardCapabilities;
use crate::core::errors::{DomainError, Result};
use crate::core::use_cases::ai_voice::CardTeachingItem;

#[derive(Debug, Clone)]
pub struct CardTeachingCatalog {
    pub items: Vec<CardTeachingItem>,
    pub capabilities: CardCapabilities,
}

#[derive(Debug, Default)]
pub struct CardTeachingParser;

impl CardTeachingParser {
    /// 兼容现有 `items_data`：id/text/text_english/regions/audio_cn_url。
    /// 显式笔顺声明优先；旧卡片未声明时，对纯常用汉字词启用 App 内置笔顺库。
    pub fn parse(&self, raw_items: &[Value]) -> Result<CardTeachingCatalog> {
        let mut parsed = raw_items
            .iter()
            .filter_map(Self::parse_item)
            .collect::<Vec<_>>();
        parsed.sort_by_key(|(index, _)| *index);

        let mut seen = HashSet::new();
        let items = parsed
            .into_iter()
            .map(|(_, item)| item)
            .filter(|item| seen.insert(item.id.clone()))
            .collect::<Vec<_>>();
        if items.is_empty() {
            return Err(DomainError::Validation(
                "card has no valid AI voice teaching items".into(),
            ));
        }

        let capabilities = CardCapabilities {
            hotspot_item_ids: items
                .iter()
                .filter(|item| item.has_hotspot)
                .map(|item| item.id.clone())
                .collect(),
            stroke_item_ids: items
                .iter()
                .filter(|item| item.has_stroke)
                .map(|item| item.id.clone())
                .collect(),
            audio_item_ids: items
                .iter()
                .filter(|item| item.audio_url.is_some())
                .map(|item| item.id.clone())
                .collect(),
        };
        if capabilities.hotspot_item_ids.is_empty() {
            return Err(DomainError::Validation(
                "card has no valid object hotspot".into(),
            ));
        }
        Ok(CardTeachingCatalog {
            items,
            capabilities,
        })
    }

    fn parse_item(value: &Value) -> Option<(i64, CardTeachingItem)> {
        let object = value.as_object()?;
        let id = object.get("id")?.as_str()?.trim();
        let chinese = object.get("text")?.as_str()?.trim();
        if id.is_empty() || chinese.is_empty() {
            return None;
        }
        let has_hotspot = object
            .get("regions")
            .and_then(Value::as_array)
            .is_some_and(|regions| {
                regions.iter().any(|region| {
                    region.get("region_type").and_then(Value::as_str) == Some("object")
                        && region
                            .get("coordinate")
                            .and_then(Value::as_array)
                            .is_some_and(|points| points.len() >= 2)
                })
            });
        let explicit_stroke = object
            .get("stroke_available")
            .or_else(|| object.get("has_stroke"))
            .and_then(Value::as_bool);
        let stroke_chars_declared = object
                .get("stroke_chars")
                .and_then(Value::as_array)
                .is_some_and(|chars| !chars.is_empty());
        let has_stroke = explicit_stroke.unwrap_or_else(|| {
            stroke_chars_declared
                || (chinese.chars().any(Self::is_cjk)
                    && chinese
                        .chars()
                        .filter(|character| !character.is_whitespace())
                        .all(Self::is_cjk))
        });
        let string = |key: &str| {
            object
                .get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        Some((
            object
                .get("index")
                .and_then(Value::as_i64)
                .unwrap_or(i64::MAX),
            CardTeachingItem {
                id: id.to_owned(),
                chinese: chinese.to_owned(),
                english: string("text_english"),
                audio_url: string("audio_cn_url"),
                has_hotspot,
                has_stroke,
            },
        ))
    }

    fn is_cjk(character: char) -> bool {
        matches!(character as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parses_current_card_shape_and_capabilities() {
        let raw = vec![
            json!({"id":"b","index":2,"text":"米饭","regions":[]}),
            json!({
                "id":"a","index":1,"text":"苹果","text_english":"Apple",
                "audio_cn_url":"https://audio/apple.mp3","stroke_available":true,
                "regions":[{"region_type":"object","coordinate":[{"x":1},{"x":2}]}]
            }),
            json!({"id":"broken","regions":[]}),
        ];
        let catalog = CardTeachingParser.parse(&raw).unwrap();
        assert_eq!(catalog.items.len(), 2);
        assert_eq!(catalog.items[0].id, "a");
        assert!(catalog.capabilities.hotspot_item_ids.contains("a"));
        assert!(catalog.capabilities.audio_item_ids.contains("a"));
        assert!(catalog.capabilities.stroke_item_ids.contains("a"));
    }

    #[test]
    fn rejects_card_without_object_hotspot() {
        let raw = vec![json!({"id":"a","text":"苹果","regions":[]})];
        assert!(CardTeachingParser.parse(&raw).is_err());
    }

    #[test]
    fn enables_bundled_strokes_for_legacy_chinese_items() {
        let raw = vec![json!({
            "id":"apple","text":"苹果",
            "regions":[{"region_type":"object","coordinate":[{"x":1},{"x":2}]}]
        })];
        let catalog = CardTeachingParser.parse(&raw).unwrap();
        assert!(catalog.capabilities.stroke_item_ids.contains("apple"));
    }
}
