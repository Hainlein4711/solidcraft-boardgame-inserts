#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod box_planner;
mod card_tray;
mod common;
mod defaults;
mod host;
mod token_tray;
mod tray;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-dialog-plugin" });

    use craft::plugin::{storage, user_storage};
    use craft::plugin::types::{FieldFailure, PluginError};
    use exports::craft::plugin::dialog_provider;
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};

    use crate::box_planner;
    use crate::card_tray;
    use crate::common::{self, PlanError, Step};
    use crate::defaults;
    use crate::host::commands;
    use crate::token_tray;

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            commands::start();
            run_entry(&entry, &params).map_err(|e| commands::name_field(&entry, e))
        }
    }

    impl dialog_provider::Guest for Plugin {
        fn update_fields(entry: String, _values: String) -> Result<String, PluginError> {
            let saved = match user_storage::get(defaults::KEY)? {
                Some(text) => parse(&text)?,
                None => Value::Null,
            };
            Ok(defaults::patches(&entry, &saved).to_string())
        }
    }

    fn run_entry(entry: &str, params: &str) -> Result<String, PluginError> {
        let params: Value =
            serde_json::from_str(params).map_err(|e| invalid("params", e.to_string()))?;
        let result = match entry {
            "card-tray" => run_card_tray(&params),
            "token-tray" => run_token_tray(&params),
            "box-planner" => run_box_planner(&params),
            "save-defaults" => run_save_defaults(&params),
            other => Err(invalid("entry", format!("unknown entry: {other}"))),
        };
        if let Ok(ref reply_str) = result
            && entry != "save-defaults"
        {
            let _ = commands::run("view.fit", "{}");
            let _ = storage::put_blob("last_run.json", params.to_string().as_bytes(), false, false);
            if let Ok(mut v) = serde_json::from_str::<Value>(reply_str)
                && let Some(obj) = v.as_object_mut()
            {
                obj.entry("print_orientation").or_insert_with(|| {
                    json!("Print trays flat on their base; slide-in lids print flat face-down.")
                });
                obj.entry("next_step").or_insert_with(|| {
                    json!("Export all trays together as STL + BOM with Project Bundle Exporter.")
                });
                return Ok(v.to_string());
            }
        }
        result
    }

    fn run_save_defaults(params: &Value) -> Result<String, PluginError> {
        let saved = defaults::to_store(params).map_err(from_plan)?;
        user_storage::set(defaults::KEY, &saved.to_string())?;
        Ok(json!({"saved": true, "defaults": saved}).to_string())
    }

    fn run_steps(steps: &[Step], fallbacks: &[String]) -> Result<Vec<String>, PluginError> {
        let mut names: Vec<String> = fallbacks.to_vec();
        for step in steps {
            let mut call = step.params.clone();
            if !step.creates
                && let Some(target) = names.get(step.part)
            {
                call["targets"] = json!([target]);
            }
            let reply = commands::run(step.command, &call.to_string())?;
            if step.creates
                && let Some(slot) = names.get_mut(step.part)
            {
                *slot = created(&reply, slot);
            }
        }
        Ok(names)
    }

    fn origin() -> Result<f64, PluginError> {
        let measure = parse(&commands::run("inspect.measure", "{}")?)?;
        Ok(common::origin_x(&measure))
    }

    fn run_card_tray(params: &Value) -> Result<String, PluginError> {
        let r = card_tray::request(params).map_err(from_plan)?;
        let names = run_steps(
            &card_tray::steps(&r, origin()?),
            &[card_tray::BODY.to_string()],
        )?;
        Ok(card_tray::reply(&r, &names[0]).to_string())
    }

    fn run_token_tray(params: &Value) -> Result<String, PluginError> {
        let r = token_tray::request(params).map_err(from_plan)?;
        let names = run_steps(
            &token_tray::steps(&r, origin()?),
            &[token_tray::BODY.to_string(), token_tray::LID.to_string()],
        )?;
        let lid = if r.lid {
            names.get(1).map(String::as_str)
        } else {
            None
        };
        Ok(token_tray::reply(&r, &names[0], lid).to_string())
    }

    fn run_box_planner(params: &Value) -> Result<String, PluginError> {
        let r = box_planner::request(params).map_err(from_plan)?;
        let fallbacks: Vec<String> = r.trays.iter().map(|t| t.name.clone()).collect();
        let names = run_steps(&box_planner::steps(&r, origin()?), &fallbacks)?;
        Ok(box_planner::reply(&r, &names).to_string())
    }

    fn created(reply: &str, fallback: &str) -> String {
        serde_json::from_str::<Value>(reply)
            .ok()
            .and_then(|v| {
                v.get("created_bodies")?
                    .get(0)?
                    .as_str()
                    .map(str::to_string)
            })
            .unwrap_or_else(|| fallback.to_string())
    }

    fn parse(text: &str) -> Result<Value, PluginError> {
        serde_json::from_str(text).map_err(|e| invalid("reply", e.to_string()))
    }

    fn from_plan(e: PlanError) -> PluginError {
        match e {
            PlanError::Field { field, reason } => invalid(field, reason),
        }
    }

    fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: field.into(),
            reason: reason.into(),
        })
    }

    export!(Plugin);
}
