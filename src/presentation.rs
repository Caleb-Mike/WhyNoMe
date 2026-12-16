use crate::catalog::Shortcut;

pub struct DisplayRow {
    #[cfg_attr(not(feature = "gui"), allow(dead_code))]
    pub keys: String,
    pub action: String,
    pub target: String,
}
pub fn display_row(s: Shortcut) -> DisplayRow {
    let (mode, action) = if s.action.starts_with('[') {
        s.action
            .split_once(']')
            .map(|(m, a)| (m.trim_start_matches('['), a.trim()))
            .unwrap_or(("", s.action.as_str()))
    } else {
        ("", s.action.as_str())
    };
    // Snapshot imports retain original action names for auditing; the panel
    // shows just the translated action, never the source path or audit suffix.
    let action = action
        .rsplit_once('（')
        .filter(|(_, suffix)| suffix.ends_with('）') && suffix.trim_end_matches('）').is_ascii())
        .map(|(main, _)| main)
        .unwrap_or(action)
        .to_owned();
    let target = match s.scope.as_str() {
        "desktop" if s.id.starts_with("whynome.") => "WhyNoMe".to_owned(),
        "desktop" if s.id.contains("dms") => "DMS".to_owned(),
        "desktop" => "niri".to_owned(),
        "app:kitty" => "Kitty".to_owned(),
        "tool:vim" => format!(
            "Vim{}",
            if mode.is_empty() {
                String::new()
            } else {
                format!(" · {}", mode.replace("内置常用／", ""))
            }
        ),
        "tool:codex" => format!(
            "Codex{}",
            match mode {
                "Vim normal" => " · 普通模式",
                "Vim operator" => " · 操作模式",
                "Vim text object" => " · 文本对象",
                "Vim search" => " · 搜索模式",
                "Pager" => " · 对话记录",
                "List" => " · 列表",
                "Agents" => " · 任务",
                "Approval" => " · 审批",
                _ => "",
            }
        ),
        "tool:dms-launcher" => "DMS · 启动器".into(),
        "tool:dms-clipboard" => "DMS · 剪贴板".into(),
        "tool:dms-notifications" => "DMS · 通知".into(),
        "tool:dms-files" => "DMS · 文件".into(),
        other => other
            .strip_prefix("app:")
            .or_else(|| other.strip_prefix("tool:"))
            .unwrap_or(other)
            .to_owned(),
    };
    DisplayRow {
        keys: s.keys.join(" → "),
        action,
        target,
    }
}
