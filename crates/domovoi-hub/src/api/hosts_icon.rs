//! A host's icon: the guess from its stored profile and the owner's override.

use axum::Json;
use axum::extract::{Path, State};
use domovoi_core::{HostIcon, IconHint};
use serde_json::json;

use super::audit_note::note;
use super::dto_admin::{HostDto, HostIconRequest};
use super::error::{ApiError, ErrorBody};
use super::hosts::host_dto;
use super::{ApiState, Authed, host_named};
use crate::profile::HostProfile;

/// Words on a battery line that mean the battery is not the machine's own: a wireless mouse,
/// keyboard or headset (`hidpp_battery_0`), or a UPS the machine is plugged into.
const NOT_OWN_BATTERY: &[&str] = &[
    "hidpp",
    "mouse",
    "keyboard",
    "headset",
    "headphone",
    "controller",
    "wacom",
    "ups",
];

/// Whether one line of profile output names the machine's own battery: a `BAT0`-style power
/// supply, or a battery that is not a peripheral's or a UPS's.
fn names_own_battery(line: &str) -> bool {
    let power_supply = line
        .match_indices("BAT")
        .any(|(at, _)| line[at + 3..].starts_with(|c: char| c.is_ascii_digit()));
    let lower = line.to_lowercase();
    let battery = lower.contains("battery") && !NOT_OWN_BATTERY.iter().any(|w| lower.contains(w));
    power_supply || battery
}

/// Whether any section of `profile` names the machine's own battery.
fn has_battery(profile: &HostProfile) -> bool {
    profile
        .sections
        .iter()
        .any(|section| section.text.lines().any(names_own_battery))
}

/// The icon the hub guesses for a host of `kind` (the wire kind word) with `profile`, when
/// it has one.
pub(super) fn guess(kind: &str, profile: Option<&HostProfile>) -> HostIcon {
    let hint = match profile {
        Some(profile) => IconHint {
            kind,
            os: Some(profile.facts.os.as_str()),
            arch: Some(profile.facts.arch.as_str()),
            memory_bytes: Some(profile.facts.mem_total_bytes),
            has_battery: has_battery(profile),
        },
        None => IconHint {
            kind,
            ..IconHint::default()
        },
    };
    HostIcon::guess(&hint)
}

/// Sets the icon of host `name`, or returns it to the automatic guess with `null`.
#[utoipa::path(
    put, path = "/api/v1/hosts/{name}/icon", operation_id = "set_host_icon", tag = "hosts",
    params(("name" = String, Path, description = "Host name")),
    request_body = HostIconRequest,
    responses(
        (status = 200, description = "The host with its new icon", body = HostDto),
        (status = 400, description = "Not one of the host icons", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "No such host", body = ErrorBody),
    )
)]
pub(super) async fn set_icon(
    State(state): State<ApiState>,
    auth: Authed,
    Path(name): Path<String>,
    Json(body): Json<HostIconRequest>,
) -> Result<Json<HostDto>, ApiError> {
    let host = host_named(&state, &name).await?;
    let icon = match body.icon.as_deref() {
        None => None,
        Some(text) => Some(text.parse::<HostIcon>().map_err(|_| {
            ApiError::BadRequest(format!(
                "`{text}` is not a host icon; use one of: {}",
                HostIcon::ALL.map(HostIcon::as_str).join(", ")
            ))
        })?),
    };
    state
        .services()
        .hosts
        .set_icon(&auth.caller(), host.id, icon)
        .await?;
    note(
        &state,
        format!("user:{}", auth.0.user.id),
        "host.icon_set",
        format!("host:{}", host.name),
        json!({ "icon": icon.map(HostIcon::as_str) }),
    )
    .await;
    Ok(Json(host_dto(&state, &host).await?))
}

#[cfg(test)]
mod tests {
    use super::names_own_battery;

    #[test]
    fn counts_a_laptop_battery_and_not_a_mouse_or_a_ups() {
        assert!(names_own_battery(
            "/sys/class/power_supply/BAT0/capacity: 81"
        ));
        assert!(names_own_battery("  native-path:          BAT1"));
        assert!(names_own_battery("battery: 64% discharging"));
        assert!(!names_own_battery("power.hidpp_battery_0.capacity_pct 77"));
        assert!(!names_own_battery(
            "/org/freedesktop/UPower/devices/ups_hiddev0 battery 100%"
        ));
        assert!(!names_own_battery("Logitech MX Keys keyboard battery: 58%"));
        assert!(!names_own_battery("BATCH jobs: 3"));
    }
}
