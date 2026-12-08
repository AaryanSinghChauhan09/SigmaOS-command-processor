#![forbid(unsafe_code)]
//! SigmaOS-command-processor — kernel cmdline & shell inventory.
//!
//! Parses /proc/cmdline (key=value + flags), inventories login
//! shells from /etc/shells, detects the user's shell, and
//! audits boot-parameter security posture.

/// One cmdline token.
#[derive(Debug, Clone, PartialEq)]
pub enum CmdlineArg {
    Flag(String),             // "quiet", "splash", "ro"
    KeyValue(String, String), // "root=UUID=..." -> ("root","UUID=...")
    Positional(String),
}

/// Parse /proc/cmdline text.
pub fn parse_cmdline(text: &str) -> Vec<CmdlineArg> {
    text.split_whitespace()
        .map(|t| {
            if let Some((k, v)) = t.split_once('=') {
                CmdlineArg::KeyValue(k.to_string(), v.to_string())
            } else {
                CmdlineArg::Flag(t.to_string())
            }
        })
        .collect()
}

/// Lookup a key=value arg.
pub fn get_arg<'a>(args: &'a [CmdlineArg], key: &str) -> Option<&'a str> {
    args.iter().find_map(|a| match a {
        CmdlineArg::KeyValue(k, v) if k == key => Some(v.as_str()),
        _ => None,
    })
}

/// All flag names.
pub fn flags(args: &[CmdlineArg]) -> Vec<&str> {
    args.iter()
        .filter_map(|a| match a {
            CmdlineArg::Flag(f) => Some(f.as_str()),
            _ => None,
        })
        .collect()
}

/// Parse /etc/shells (one path per line, # comments).
pub fn parse_etc_shells(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// Is `shell` a valid login shell per /etc/shells?
pub fn is_login_shell(shell: &str, shells: &[String]) -> bool {
    shells.iter().any(|s| s == shell)
}

/// Boot-param security findings.
pub fn security_findings(args: &[CmdlineArg]) -> Vec<String> {
    let mut f = Vec::new();
    let has = |flag: &str| {
        args.iter()
            .any(|a| matches!(a, CmdlineArg::Flag(x) if x == flag))
    };
    let get = |k: &str| get_arg(args, k);
    if get("init=/bin/sh").is_some() || get("init=/bin/bash").is_some() {
        f.push("init= overrides to a shell — single-user/debug mode".into());
    }
    if get("rdinit=").is_some() {
        f.push("rdinit= overrides initramfs init".into());
    }
    if has("initcall_debug") || has("ignore_loglevel") {
        f.push("debug boot flags present (ignore_loglevel/initcall_debug)".into());
    }
    if get("selinux").map(|v| v == "0").unwrap_or(false)
        || get("security").map(|v| v.contains("none")).unwrap_or(false)
    {
        f.push("LSM disabled via cmdline (selinux=0/security=none)".into());
    }
    if get("apparmor").map(|v| v == "0").unwrap_or(false) {
        f.push("apparmor=0 disables AppArmor".into());
    }
    if get("sysrq_always_enabled").is_some() || has("sysrq_always_enabled") {
        f.push("sysrq always enabled — magic SysRq key active".into());
    }
    if has("nomodeset") {
        f.push("nomodeset — kernel modesetting disabled".into());
    }
    f
}

/// Boot-mode classification.
pub fn boot_mode(args: &[CmdlineArg]) -> &'static str {
    let has = |f: &str| {
        args.iter()
            .any(|a| matches!(a, CmdlineArg::Flag(x) if x == f))
    };
    let get = |k: &str| get_arg(args, k);
    if get("init").is_some() {
        "debug-shell"
    } else if has("single") || has("1") || has("s") || has("S") {
        "single-user"
    } else if has("rescue") {
        "rescue"
    } else if has("emergency") {
        "emergency"
    } else if has("recovery") {
        "recovery"
    } else {
        "normal"
    }
}

/// Live: /proc/cmdline + /etc/shells + $SHELL.
pub fn live() -> (Vec<CmdlineArg>, Vec<String>, String) {
    let cmdline = std::fs::read_to_string("/proc/cmdline")
        .map(|t| parse_cmdline(&t))
        .unwrap_or_default();
    let shells = std::fs::read_to_string("/etc/shells")
        .map(|t| parse_etc_shells(&t))
        .unwrap_or_default();
    let shell = std::env::var("SHELL").unwrap_or_default();
    (cmdline, shells, shell)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args() {
        let a = parse_cmdline("BOOT_IMAGE=/vmlinuz root=UUID=abc ro quiet splash init=/bin/sh");
        assert!(get_arg(&a, "root").unwrap().starts_with("UUID="));
        assert!(flags(&a).contains(&"quiet"));
        assert!(!flags(&a).contains(&"init=/bin/sh")); // init= is KV not flag
        assert!(get_arg(&a, "init") == Some("/bin/sh"));
    }

    #[test]
    fn security_flags() {
        let a = parse_cmdline("ro quiet selinux=0 sysrq_always_enabled");
        let f = security_findings(&a);
        assert!(f.iter().any(|s| s.contains("LSM disabled")));
        assert!(f.iter().any(|s| s.contains("SysRq")));
    }

    #[test]
    fn boot_modes() {
        assert_eq!(boot_mode(&parse_cmdline("ro single")), "single-user");
        assert_eq!(boot_mode(&parse_cmdline("ro quiet")), "normal");
        assert_eq!(boot_mode(&parse_cmdline("init=/bin/bash")), "debug-shell");
    }

    #[test]
    fn shells_parse() {
        let s = parse_etc_shells("/bin/sh\n/bin/bash\n# comment\n\n/usr/bin/zsh\n");
        assert_eq!(s, vec!["/bin/sh", "/bin/bash", "/usr/bin/zsh"]);
        assert!(is_login_shell("/bin/bash", &s));
        assert!(!is_login_shell("/bin/fish", &s));
    }
}
