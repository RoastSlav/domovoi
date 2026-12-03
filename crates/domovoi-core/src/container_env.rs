//! Removal of secrets from container inspect output, shared by the checks crate and the
//! privileged helper so the two can never drift.

/// Replaces every `Config.Env` entry with its variable name alone, since values often hold
/// secrets.
pub fn strip_env(inspect: &mut serde_json::Value) {
    let Some(env) = inspect
        .get_mut("Config")
        .and_then(|c| c.get_mut("Env"))
        .and_then(serde_json::Value::as_array_mut)
    else {
        return;
    };
    for entry in env.iter_mut() {
        let name = entry
            .as_str()
            .map(|e| e.split('=').next().unwrap_or_default().to_owned())
            .unwrap_or_default();
        *entry = serde_json::Value::String(name);
    }
}

#[cfg(test)]
mod tests {
    use super::strip_env;
    use serde_json::json;

    #[test]
    fn env_values_are_replaced_by_their_names() {
        let mut inspect = json!({"Config": {"Env": ["TOKEN=hunter2", "EMPTY=", "BARE", "A=b=c"]}});
        strip_env(&mut inspect);
        assert_eq!(
            inspect["Config"]["Env"],
            json!(["TOKEN", "EMPTY", "BARE", "A"])
        );
    }

    #[test]
    fn inspect_without_env_is_left_alone() {
        let mut inspect = json!({"Config": {"Image": "x"}, "Id": "1"});
        let before = inspect.clone();
        strip_env(&mut inspect);
        assert_eq!(inspect, before);
    }

    #[test]
    fn non_string_env_entries_become_empty_strings() {
        let mut inspect = json!({"Config": {"Env": [7]}});
        strip_env(&mut inspect);
        assert_eq!(inspect["Config"]["Env"], json!([""]));
    }
}
