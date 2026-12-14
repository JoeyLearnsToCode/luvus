use super::types::{
    AgentDescriptor, AutomationLaunch, AutomationOperations, DiscoveryOperations,
    IdentityDescriptor, SessionOperations,
};

mod integration;
pub(in crate::agent) mod sessions;
#[cfg(test)]
pub(super) use sessions::{latest as codebuddy_latest, recent as codebuddy_recent};

pub(super) const DESCRIPTOR: AgentDescriptor = AgentDescriptor {
    id: "codebuddy",
    aliases: &["cbc", "codebuddy-code"],
    launch_command: "codebuddy",
    // `-p` leaves CodeBuddy Code non-interactive, so an ORCH briefing must be
    // followed by an explicit permission policy (see cli-reference.md).
    task_prompt_args: &["-p", "--permission-mode", "auto"],
    automation: Some(AutomationOperations {
        read_only: Some(AutomationLaunch {
            args: &["--permission-mode", "plan", "-p"],
        }),
        workspace: Some(AutomationLaunch {
            args: &["--permission-mode", "auto", "-p"],
        }),
        // `dontAsk` refuses unapproved actions; `-y` is the reviewed bypass.
        full_access: Some(AutomationLaunch {
            args: &["-y", "-p"],
        }),
    }),
    identity: IdentityDescriptor {
        distinct: &["codebuddy", "codebuddy-code", "cbc"],
        ambiguous: &[],
        binary_matcher: None,
        // Exact npm scope from @tencent-ai/codebuddy-code/package.json.
        interpreter_packages: &["@tencent-ai/codebuddy-code"],
        overlap_priority: 0,
    },
    sessions: Some(SessionOperations {
        discovery: Some(DiscoveryOperations {
            base: sessions::base,
            recent: sessions::recent,
            latest: sessions::latest,
            list: Some(sessions::list),
            titled: None,
        }),
        resume: |session| format!("codebuddy --resume {session}\r"),
        fork: Some(|session| format!("codebuddy --resume {session} --fork-session\r")),
    }),
    integration: Some(integration::OPERATIONS),
};
