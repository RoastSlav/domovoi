//! `smart.health`: disk health from SMART, with counters tracked as deltas.
//!
//! - **Source:** `smartctl --scan-open`, then `smartctl --all` per device, as JSON. Disks
//!   in standby are not woken. A disk that is still listed but answers nothing that run
//!   (standby, or unreadable for a moment) repeats its last reading with the time it was
//!   taken, so a sleeping disk is never shown as "no longer reported"; only a disk gone from
//!   the scan drops its facts.
//! - **Counters** fire on an **increase** over the baseline kept in state. The first sight
//!   of a counter is measured from zero for the critical counters and reallocated sectors,
//!   so a disk that is already bad when the agent is installed is reported ("already N at
//!   the first check"); the other counters record the first value without firing. A drop
//!   (a replaced disk) re-baselines silently. A counter keeps firing until
//!   [`acknowledge`] moves its baseline.
//!   - ATA 197 (pending) and 198 (offline uncorrectable): critical.
//!   - ATA 5 (reallocated) and 187 (reported uncorrect): warning.
//!   - ATA 199 (CRC errors): warning, with a `hint` to check the cable.
//!   - NVMe `media_errors`: critical.
//! - **Device conditions** (target: the device): NVMe `critical_warning != 0` or a failed
//!   overall assessment → critical; NVMe `percentage_used` ≥ 90 or temperature ≥ 70 °C →
//!   warning.
//! - **Targets:** the device (`/dev/sda`) and `<device>:<counter>`
//!   (`/dev/sda:current_pending_sector`).
//! - **Evidence:** `value`, `previous`, `delta` for counters; `model`, `serial`,
//!   `power_on_hours`, `temperature_c` on every observation.
//! - **Facts:** `smart.<disk>.health` (text), `smart.<disk>.temperature_c` (°C),
//!   `smart.<disk>.kind` (NVMe or SATA), `smart.<disk>.model` (text) and
//!   `smart.<disk>.power_on_hours` (h).

mod parse;

use std::collections::BTreeMap;

use async_trait::async_trait;
use domovoi_core::helper::read::DeviceRef;
use domovoi_core::ports::PrivilegedError;
use domovoi_core::{CheckKey, Severity, SignalClass, ValidationError};
use jiff::SignedDuration;

pub use parse::{NvmeHealth, Report, Scan, ScanDevice, parse_report, parse_scan};

use crate::commands::DevicePath;
use crate::framework::{
    Check, CheckContext, CheckError, CheckReport, CheckState, Observation, int, key, number_fact,
    run_command, target, text_fact,
};
use crate::learn::{load_json, save_json};

/// A disk's last health, temperature, kind, model and hours, with when they were read.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Reading {
    health: String,
    temperature_c: Option<f64>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    power_on_hours: Option<u64>,
    at: jiff::Timestamp,
}

/// The facts of one reading of `disk`, stamped with the time it was taken.
fn reading_facts(
    host: domovoi_core::HostId,
    disk: &str,
    reading: &Reading,
) -> Vec<domovoi_core::DigestFact> {
    let mut facts = vec![text_fact(
        host,
        format!("smart.{disk}.health"),
        format!("SMART health of {disk}"),
        reading.health.clone(),
        reading.at,
    )];
    if let Some(temp) = reading.temperature_c {
        facts.push(number_fact(
            host,
            format!("smart.{disk}.temperature_c"),
            format!("Temperature of {disk}"),
            temp,
            "°C",
            reading.at,
        ));
    }
    if let Some(kind) = &reading.kind {
        facts.push(text_fact(
            host,
            format!("smart.{disk}.kind"),
            format!("Disk type of {disk}"),
            kind.clone(),
            reading.at,
        ));
    }
    if let Some(model) = &reading.model {
        facts.push(text_fact(
            host,
            format!("smart.{disk}.model"),
            format!("Model of {disk}"),
            model.clone(),
            reading.at,
        ));
    }
    if let Some(hours) = reading.power_on_hours {
        facts.push(number_fact(
            host,
            format!("smart.{disk}.power_on_hours"),
            format!("Power-on hours of {disk}"),
            hours as f64,
            "h",
            reading.at,
        ));
    }
    facts
}

/// The state key of the counter baselines.
pub const COUNTERS_STATE: &str = "counters";
/// The state key of each disk's last reading, repeated while the disk sleeps.
pub const READINGS_STATE: &str = "last_readings";
/// Most devices checked in one run.
pub const MAX_DEVICES: usize = 32;
/// NVMe wear at which the check warns, in percent.
pub const WEAR_WARNING_PCT: u64 = 90;
/// NVMe temperature at which the check warns.
pub const NVME_TEMP_WARNING_C: i64 = 70;

/// A tracked SMART counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counter {
    /// The ATA attribute id; `None` for NVMe `media_errors`.
    pub ata_id: Option<u16>,
    /// The name used in targets.
    pub name: &'static str,
    /// How bad an increase is.
    pub severity: Severity,
    /// Advice shown with an increase.
    pub hint: Option<&'static str>,
}

impl Counter {
    /// Whether a non-zero value at the first check is itself a finding: the critical
    /// counters (pending and offline sectors, NVMe media errors) and reallocated sectors.
    #[must_use]
    pub fn reports_on_first_sight(&self) -> bool {
        self.severity == Severity::Critical || self.ata_id == Some(5)
    }
}

/// Every counter the check tracks.
pub const COUNTERS: &[Counter] = &[
    Counter {
        ata_id: Some(5),
        name: "reallocated_sector_ct",
        severity: Severity::Warning,
        hint: None,
    },
    Counter {
        ata_id: Some(187),
        name: "reported_uncorrect",
        severity: Severity::Warning,
        hint: None,
    },
    Counter {
        ata_id: Some(197),
        name: "current_pending_sector",
        severity: Severity::Critical,
        hint: None,
    },
    Counter {
        ata_id: Some(198),
        name: "offline_uncorrectable",
        severity: Severity::Critical,
        hint: None,
    },
    Counter {
        ata_id: Some(199),
        name: "udma_crc_error_count",
        severity: Severity::Warning,
        hint: Some("CRC errors usually mean a loose or bad SATA cable; check the cable"),
    },
    Counter {
        ata_id: None,
        name: "media_errors",
        severity: Severity::Critical,
        hint: None,
    },
];

/// Counter baselines keyed by `<device>:<counter>`.
pub type Baselines = BTreeMap<String, u64>;

fn counter_key(device: &str, counter: &str) -> String {
    format!("{device}:{counter}")
}

/// Moves the baseline of `counter` on `device` to `value`, so the check stops firing until
/// the counter grows again. Called when a human acknowledges the increase.
pub fn acknowledge(state: &mut CheckState, device: &str, counter: &str, value: u64) {
    let mut baselines: Baselines = load_json(state, COUNTERS_STATE);
    baselines.insert(counter_key(device, counter), value);
    save_json(state, COUNTERS_STATE, &baselines);
}

/// The `smart.health` check.
pub struct SmartHealth {
    key: CheckKey,
}

impl SmartHealth {
    /// The check.
    pub fn new() -> Result<Self, ValidationError> {
        Ok(Self {
            key: key("smart.health")?,
        })
    }
}

fn with_identity(obs: Observation, report: &Report) -> Observation {
    let mut obs = obs;
    if let Some(model) = &report.model_name {
        obs = obs.with_text("model", model.clone());
    }
    if let Some(serial) = &report.serial_number {
        obs = obs.with_text("serial", serial.clone());
    }
    if let Some(hours) = report.power_on_hours() {
        obs = obs.with("power_on_hours", int(hours));
    }
    if let Some(temp) = report.temperature_c() {
        obs = obs.with("temperature_c", domovoi_core::EvidenceValue::Int(temp));
    }
    obs
}

/// Problems that concern the whole device, worst first.
fn device_problems(report: &Report) -> Vec<(Severity, String)> {
    let mut problems = Vec::new();
    if report.smart_status.is_some_and(|s| !s.passed) {
        problems.push((
            Severity::Critical,
            "SMART overall assessment failed".to_owned(),
        ));
    }
    if let Some(nvme) = report.nvme_smart_health_information_log {
        if nvme.critical_warning != 0 {
            problems.push((
                Severity::Critical,
                format!("NVMe critical warning 0x{:02x}", nvme.critical_warning),
            ));
        }
        if let Some(used) = nvme.percentage_used.filter(|u| *u >= WEAR_WARNING_PCT) {
            problems.push((Severity::Warning, format!("{used}% of rated life used")));
        }
        if let Some(temp) = nvme.temperature.filter(|t| *t >= NVME_TEMP_WARNING_C) {
            problems.push((Severity::Warning, format!("running at {temp} °C")));
        }
    }
    problems.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
    problems
}

/// Observations for one device's report, updating `baselines`.
#[must_use]
pub fn evaluate(device: &str, report: &Report, baselines: &mut Baselines) -> Vec<Observation> {
    let mut out = Vec::new();
    let problems = device_problems(report);
    let device_obs = match problems.first() {
        Some((severity, _)) => {
            let summary = problems
                .iter()
                .map(|(_, p)| p.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            Observation::firing(target(device), *severity, format!("{device}: {summary}"))
        }
        None => Observation::ok(target(device), format!("{device} is healthy")),
    };
    out.push(with_identity(device_obs, report));

    for counter in COUNTERS {
        let current = match counter.ata_id {
            Some(id) => report.ata_raw(id),
            None => report
                .nvme_smart_health_information_log
                .and_then(|n| n.media_errors),
        };
        let Some(current) = current else { continue };
        let key = counter_key(device, counter.name);
        // The first sight of a counter that matters is measured from zero, so a disk that
        // already has pending sectors or media errors is a finding at once, and it keeps
        // firing until a person acknowledges it.
        let first_sight_base = if counter.reports_on_first_sight() {
            0
        } else {
            current
        };
        let first_sight = !baselines.contains_key(&key);
        let previous = *baselines.entry(key.clone()).or_insert(first_sight_base);
        if current < previous {
            baselines.insert(key.clone(), current);
        }
        let obs = if current > previous {
            let delta = current - previous;
            let summary = if first_sight {
                format!(
                    "{device} {} was already {current} at the first check",
                    counter.name
                )
            } else {
                format!("{device} {} rose by {delta} to {current}", counter.name)
            };
            let mut obs = Observation::firing(target(&key), counter.severity, summary)
                .with("value", int(current))
                .with("previous", int(previous))
                .with("delta", int(delta));
            if let Some(hint) = counter.hint {
                obs = obs.with_text("hint", hint);
            }
            obs
        } else {
            Observation::ok(target(&key), format!("{device} {} is steady", counter.name))
                .with("value", int(current))
        };
        out.push(with_identity(obs, report));
    }
    out
}

/// The device names to check: from the helper's allowlisted scan when a privileged port is
/// present, else from `smartctl --scan-open`.
async fn scan_devices(ctx: &mut CheckContext<'_>) -> Result<Vec<String>, CheckError> {
    if let Some(port) = ctx.privileged {
        // A host with no SMART-capable disk (an SD card, a virtual disk) makes the scan
        // unparsable: that is "not applicable", not a failed check.
        let devices = match port.smart_scan().await.map_err(helper_error) {
            Ok(devices) => devices,
            Err(CheckError::Helper(why)) if why.contains("output_malformed") => {
                tracing::debug!("no SMART devices: {why}");
                return Ok(Vec::new());
            }
            Err(err) => return Err(err),
        };
        return Ok(devices.iter().map(|d| d.as_str().to_owned()).collect());
    }
    let scan_output = run_command(ctx, ctx.commands.smartctl_scan()?).await?;
    let scan = parse_scan(&scan_output.stdout).ok_or_else(|| CheckError::Parse {
        what: "smartctl --scan-open",
        reason: "not the expected JSON".to_owned(),
    })?;
    Ok(scan.devices.into_iter().map(|d| d.name).collect())
}

/// The `smartctl --all` JSON of `path`, through the helper when a privileged port is present.
async fn report_text(ctx: &mut CheckContext<'_>, path: &DevicePath) -> Result<String, CheckError> {
    if let Some(port) = ctx.privileged {
        let device =
            DeviceRef::parse(path.as_str()).map_err(|err| CheckError::Helper(err.to_string()))?;
        let output = port.smart_report(&device).await.map_err(helper_error)?;
        return Ok(output.json);
    }
    let output = run_command(ctx, ctx.commands.smartctl_all(path)?).await?;
    Ok(output.stdout)
}

fn helper_error(err: PrivilegedError) -> CheckError {
    CheckError::Helper(err.to_string())
}

#[async_trait]
impl Check for SmartHealth {
    fn key(&self) -> CheckKey {
        self.key.clone()
    }

    fn default_cadence(&self) -> SignedDuration {
        SignedDuration::from_hours(1)
    }

    fn class(&self) -> SignalClass {
        SignalClass::Normal
    }

    fn first_scan_class(&self) -> domovoi_core::FirstScanClass {
        domovoi_core::FirstScanClass::Real
    }

    async fn run(&self, ctx: &mut CheckContext<'_>) -> Result<CheckReport, CheckError> {
        let names = scan_devices(ctx).await?;
        let now = ctx.clock.now();
        let mut baselines: Baselines = load_json(ctx.state, COUNTERS_STATE);
        let last: BTreeMap<String, Reading> = load_json(ctx.state, READINGS_STATE);
        let mut readings: BTreeMap<String, Reading> = BTreeMap::new();
        let mut out = CheckReport::default();
        for name in names.iter().take(MAX_DEVICES) {
            let Ok(path) = DevicePath::parse(name) else {
                tracing::warn!(device = name, "skipping a device with an odd name");
                continue;
            };
            let disk = path.as_str().trim_start_matches("/dev/").to_owned();
            let text = match report_text(ctx, &path).await {
                Ok(text) => text,
                // A disk that has no SMART (an SD card, a virtual disk) makes smartctl print
                // nothing the helper can parse. That is "not applicable", not a failed check.
                Err(CheckError::Helper(why)) if why.contains("output_malformed") => {
                    tracing::debug!(device = path.as_str(), "no SMART data: {why}");
                    continue;
                }
                Err(err) => return Err(err),
            };
            let Some(report) = parse_report(&text).filter(Report::has_data) else {
                tracing::debug!(
                    device = path.as_str(),
                    "no SMART data (standby or unreadable); keeping the last reading"
                );
                // The disk is still there: repeat its last reading, dated when it was taken.
                if let Some(reading) = last.get(&disk) {
                    out.facts.extend(reading_facts(ctx.host, &disk, reading));
                    readings.insert(disk, reading.clone());
                }
                continue;
            };
            out.observations
                .extend(evaluate(path.as_str(), &report, &mut baselines));
            let health = match report.smart_status {
                Some(s) if s.passed => "PASSED",
                Some(_) => "FAILED",
                None => "unknown",
            };
            let kind = if report.nvme_smart_health_information_log.is_some() {
                Some("NVMe".to_owned())
            } else if report.ata_smart_attributes.is_some() {
                Some("SATA".to_owned())
            } else {
                None
            };
            let reading = Reading {
                health: health.to_owned(),
                temperature_c: report.temperature_c().map(|t| t as f64),
                kind,
                model: report.model_name.clone(),
                power_on_hours: report.power_on_hours(),
                at: now,
            };
            out.facts.extend(reading_facts(ctx.host, &disk, &reading));
            readings.insert(disk, reading);
        }
        save_json(ctx.state, COUNTERS_STATE, &baselines);
        // Only disks seen this run are kept, so a disk gone from the scan is forgotten.
        save_json(ctx.state, READINGS_STATE, &readings);
        Ok(out)
    }
}
