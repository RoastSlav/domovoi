//! The `services` read tool: the running systemd services with what they need and where they
//! work, read with two fixed `systemctl` templates.

use std::fmt::Write as _;

use domovoi_checks::commands::{MAX_SHOWN_UNITS, ServiceState, UnitName};

use super::tools::{execute, template};
use super::{RequestCtx, ToolFail};

/// The running services, each as its `systemctl show` properties, with the program alone in
/// place of the whole `ExecStart` record (its arguments may carry secrets).
pub(super) async fn services(ctx: &RequestCtx) -> Result<(String, bool), ToolFail> {
    let spec = ctx
        .commands
        .systemctl_services(ServiceState::Running)
        .map_err(template)?;
    let listed = execute(ctx, spec).await?;
    let units: Vec<UnitName> = listed
        .stdout
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter_map(|name| UnitName::parse(name).ok())
        .take(MAX_SHOWN_UNITS)
        .collect();
    if units.is_empty() {
        return Ok(("no running services\n".to_owned(), listed.truncated));
    }
    let spec = ctx
        .commands
        .systemctl_show_services(&units)
        .map_err(template)?;
    let shown = execute(ctx, spec).await?;
    Ok((compact(&shown.stdout), listed.truncated || shown.truncated))
}

/// `systemctl show` output with empty properties dropped and each `ExecStart` record reduced
/// to its program path.
#[must_use]
pub(crate) fn compact(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            out.push('\n');
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        if key == "ExecStart" {
            let path = value
                .split(';')
                .filter_map(|part| {
                    part.trim()
                        .trim_start_matches('{')
                        .trim()
                        .strip_prefix("path=")
                })
                .next();
            if let Some(path) = path {
                _ = writeln!(out, "ExecStart={}", path.trim());
            }
            continue;
        }
        _ = writeln!(out, "{key}={value}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::compact;

    #[test]
    fn keeps_the_program_and_drops_arguments_and_empty_properties() {
        let shown = "Id=media.service\nDescription=Media server\nUser=media\nMainPID=812\n\
Requires=network-online.target\nBindsTo=\nWorkingDirectory=\n\
ExecStart={ path=/usr/lib/media/server ; argv[]=/usr/lib/media/server --token=abc ; ignore_errors=no ; start_time=[n/a] ; pid=812 ; code=(null) ; status=0/0 }\n\
\n\
Id=other.service\nUser=\n";
        assert_eq!(
            compact(shown),
            "Id=media.service\nDescription=Media server\nUser=media\nMainPID=812\n\
Requires=network-online.target\nExecStart=/usr/lib/media/server\n\nId=other.service\n"
        );
    }
}
