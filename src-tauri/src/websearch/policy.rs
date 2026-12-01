//! 会话级联网策略：搜索只由准备阶段的统一入口执行，模型不得重复走 MCP 搜索。

use super::{DEFAULT_MCP_SERVER, SearchConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchChannel {
    Off,
    Api,
    Mcp,
}

#[derive(Debug, Clone)]
pub(crate) struct SearchPolicy {
    channel: SearchChannel,
    server: String,
    tool: String,
}

impl SearchPolicy {
    pub(crate) fn for_session(session_id: Option<&str>) -> Option<Self> {
        let sid = session_id.map(str::trim).filter(|s| !s.is_empty())?;
        let enabled = crate::db::sessions::get(sid)
            .ok()
            .flatten()
            .is_some_and(|s| s.web_search_enabled);
        let cfg = super::load_config().ok().flatten().unwrap_or_default();
        Some(Self::from_config(enabled, cfg))
    }

    fn from_config(enabled: bool, cfg: SearchConfig) -> Self {
        let channel = if !enabled {
            SearchChannel::Off
        } else if cfg.mode == "mcp" {
            SearchChannel::Mcp
        } else {
            SearchChannel::Api
        };
        Self {
            channel,
            server: if cfg.mcp_server.trim().is_empty() {
                DEFAULT_MCP_SERVER.into()
            } else {
                cfg.mcp_server
            },
            tool: cfg.mcp_tool,
        }
    }

    /// 配置中的搜索 MCP 工具始终由系统托管；其他 server 与其他能力不受影响。
    pub(crate) fn manages(&self, server: &str, tool: &str) -> bool {
        if server != self.server {
            return false;
        }
        if !self.tool.trim().is_empty() {
            return tool == self.tool;
        }
        tool.to_lowercase().contains("search")
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.channel != SearchChannel::Off
    }

    pub(crate) fn guidance(&self) -> &'static str {
        match self.channel {
            SearchChannel::Off => {
                "联网搜索当前未开启，未执行检索。请基于现有信息回答，并提示用户需要时可开启联网。"
            }
            SearchChannel::Api | SearchChannel::Mcp => {
                "准备阶段已由系统完成检索（含查询规划与质量过滤），结果在【联网证据】中。若某个概念或某个选项仍缺证据，可最多再发起 2 次补充检索：每次只查一个概念或一对关系，不要直接搜索题目答案；超过 2 次会被拒绝。需要原文时用 web_fetch。搜索失败或证据不足请如实说明，不要改走其他搜索通道。"
            }
        }
    }

    /// 补检额度用尽时的拒绝说明（P1-1）。
    pub(crate) fn supplement_exhausted(&self) -> &'static str {
        "本轮补充检索已达上限（2 次）。请用已注入的【联网证据】与题干推导作答；证据不足直接标注「来源不足」，不要继续搜索。"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(enabled: bool, mode: &str) -> SearchPolicy {
        SearchPolicy::from_config(
            enabled,
            SearchConfig {
                mode: mode.into(),
                engine: "deepseek".into(),
                ..Default::default()
            },
        )
    }

    #[test]
    fn api_and_mcp_modes_never_expose_the_configured_search_tool() {
        for mode in ["api", "mcp"] {
            let p = policy(true, mode);
            assert!(p.manages(DEFAULT_MCP_SERVER, "web_search"));
            assert!(p.manages(DEFAULT_MCP_SERVER, "multi-search"));
            assert!(!p.manages(DEFAULT_MCP_SERVER, "fetch"));
            assert!(!p.manages("filesystem", "search"));
        }
    }

    #[test]
    fn explicit_custom_tool_and_off_mode_are_deterministic() {
        let mut p = policy(false, "mcp");
        p.server = "custom".into();
        p.tool = "lookup".into();
        assert_eq!(p.channel, SearchChannel::Off);
        assert!(p.manages("custom", "lookup"));
        assert!(!p.manages("custom", "web_search"));
        assert!(p.guidance().contains("未开启"));
        assert!(!p.is_enabled());
    }

    /// P1-1:联网开启时不再是「一律禁止」,而是有限补检(与预算常量一致)。
    #[test]
    fn enabled_policy_allows_bounded_supplementary_search() {
        for p in [policy(true, "api"), policy(true, "mcp")] {
            let g = p.guidance();
            assert!(p.is_enabled());
            assert!(g.contains("补充检索"), "{g}");
            assert!(
                g.contains(&format!("{} 次", super::super::SUPPLEMENT_LIMIT)),
                "{g}"
            );
            assert!(!g.contains("禁止重复调用"));
            assert!(p.supplement_exhausted().contains("上限"));
        }
    }
}
