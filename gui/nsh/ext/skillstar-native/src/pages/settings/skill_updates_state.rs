//! 设置「技能更新」。

use serde_json::Value;

/// skill_updates.json 的两字段（SkillUpdateConfig 的 serde 形状）。
#[derive(Clone, Debug, PartialEq)]
pub struct SkillUpdatesDto {
    pub auto_update: bool,
    pub interval_minutes: f64,
}

impl Default for SkillUpdatesDto {
    fn default() -> Self {
        Self { auto_update: false, interval_minutes: 60.0 }
    }
}

pub const SKILL_UPDATE_INTERVALS: [u32; 5] = [15, 30, 60, 360, 1440];

/// `asSkillUpdates`：缺 interval 或非数值回落 60。
#[allow(
    dead_code,
    reason = "宽松 JSON 解析层按 Kit skill_updates_state 落盘；nsh 桥传 typed DTO，只有单测在用"
)]
pub fn as_skill_updates(value: &Value) -> SkillUpdatesDto {
    let interval = value
        .get("interval_minutes")
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .unwrap_or(60.0);
    SkillUpdatesDto {
        auto_update: value.get("auto_update").and_then(Value::as_bool).unwrap_or(false),
        interval_minutes: interval,
    }
}

/// 频率选择 id → 分钟数（`Number.parseInt(id, 10)`）。
#[allow(
    dead_code,
    reason = "频率选择在本页由枚举直接映射；留函数与单测钉住 parseInt 语义"
)]
pub fn interval_from_id(id: &str) -> Option<u32> {
    id.parse::<u32>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn as_skill_updates_defaults_interval_to_sixty() {
        assert_eq!(as_skill_updates(&json!({})), SkillUpdatesDto::default());
        let dto = as_skill_updates(&json!({ "auto_update": true, "interval_minutes": 30 }));
        assert!(dto.auto_update);
        assert_eq!(dto.interval_minutes, 30.0);
        assert_eq!(as_skill_updates(&json!({ "interval_minutes": "bad" })).interval_minutes, 60.0);
    }

    #[test]
    fn interval_options_and_parse_match_the_choice_pills() {
        assert_eq!(SKILL_UPDATE_INTERVALS, [15, 30, 60, 360, 1440]);
        assert_eq!(interval_from_id("360"), Some(360));
        assert_eq!(interval_from_id("nope"), None);
    }
}
