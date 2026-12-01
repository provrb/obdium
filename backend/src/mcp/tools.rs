use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::atomic::{AtomicU64, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use rmcp::{
    handler::server::{router::tool::ToolRouter, tool::ToolCallContext, wrapper::Parameters},
    model::{
        CallToolRequestParams, CallToolResponse, Implementation, ServerCapabilities, ServerConfig,
    },
    service::RequestContext,
    tool, tool_handler, tool_router, ErrorData, RoleServer, ServerHandler,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

use super::{Activity, ActivityPhase, McpContext};
use crate::{
    scalar::{Scalar, Unit},
    BankNumber, Command, OBD, PAUSE_OBD_COUNT,
};

const NOT_CONNECTED: &str = "No vehicle is connected. Ask the user to plug in their ELM327 \
adapter and connect from the Connect screen in OBDium, then try again.";

const WRITES_DISABLED: &str = "This action changes vehicle state and is turned off. Ask the \
user to enable \"Allow agent to clear codes and send raw commands\" on the Agent screen in \
OBDium if they want you to do this.";

/// Longest result text copied into the activity feed.
const RESULT_PREVIEW_CHARS: usize = 2000;

static NEXT_ACTIVITY_ID: AtomicU64 = AtomicU64::new(1);

type SensorFn = fn(&mut OBD) -> Scalar;

/// Every live value an agent can ask for through `read_sensors`.
/// (name, description, reader)
const SENSORS: &[(&str, &str, SensorFn)] = &[
    ("engine_speed", "Engine speed (RPM)", |o| o.rpm()),
    ("vehicle_speed", "Vehicle speed", |o| o.vehicle_speed()),
    ("engine_load", "Calculated engine load", |o| o.engine_load()),
    ("coolant_temp", "Engine coolant temperature", |o| {
        o.coolant_temp()
    }),
    ("intake_air_temp", "Intake air temperature", |o| {
        o.intake_air_temp()
    }),
    ("ambient_air_temp", "Ambient air temperature", |o| {
        o.ambient_air_temp()
    }),
    (
        "intake_manifold_pressure",
        "Intake manifold absolute pressure",
        |o| o.intake_manifold_abs_pressure(),
    ),
    ("barometric_pressure", "Absolute barometric pressure", |o| {
        o.abs_barometric_pressure()
    }),
    ("maf_air_flow_rate", "Mass air flow rate", |o| {
        o.maf_air_flow_rate()
    }),
    ("throttle_position", "Throttle position", |o| {
        o.throttle_position()
    }),
    (
        "relative_throttle_position",
        "Relative throttle position",
        |o| o.relative_throttle_pos(),
    ),
    (
        "accelerator_pedal_position_d",
        "Accelerator pedal position D",
        |o| o.acc_pedal_position_d(),
    ),
    (
        "accelerator_pedal_position_e",
        "Accelerator pedal position E",
        |o| o.acc_pedal_position_e(),
    ),
    ("timing_advance", "Ignition timing advance", |o| {
        o.timing_advance()
    }),
    (
        "short_term_fuel_trim_bank1",
        "Short term fuel trim, bank 1",
        |o| o.short_term_fuel_trim(&BankNumber::Bank1),
    ),
    (
        "short_term_fuel_trim_bank2",
        "Short term fuel trim, bank 2",
        |o| o.short_term_fuel_trim(&BankNumber::Bank2),
    ),
    (
        "long_term_fuel_trim_bank1",
        "Long term fuel trim, bank 1",
        |o| o.long_term_fuel_trim(&BankNumber::Bank1),
    ),
    (
        "long_term_fuel_trim_bank2",
        "Long term fuel trim, bank 2",
        |o| o.long_term_fuel_trim(&BankNumber::Bank2),
    ),
    ("fuel_tank_level", "Fuel tank level", |o| {
        o.fuel_tank_level()
    }),
    ("fuel_pressure", "Fuel pressure (gauge)", |o| {
        o.fuel_pressure()
    }),
    ("fuel_rail_pressure", "Fuel rail pressure", |o| {
        o.fuel_rail_pressure()
    }),
    (
        "fuel_rail_gauge_pressure",
        "Fuel rail gauge pressure",
        |o| o.fuel_rail_guage_pressure(),
    ),
    ("engine_fuel_rate", "Engine fuel rate", |o| {
        o.engine_fuel_rate()
    }),
    ("cylinder_fuel_rate", "Cylinder fuel rate", |o| {
        o.cylinder_fuel_rate()
    }),
    ("fuel_injection_timing", "Fuel injection timing", |o| {
        o.fuel_injection_timing()
    }),
    ("ethanol_fuel_percentage", "Ethanol fuel percentage", |o| {
        o.ethanol_fuel_percentage()
    }),
    ("commanded_evap_purge", "Commanded evaporative purge", |o| {
        o.commanded_evap_purge()
    }),
    (
        "evap_system_vapor_pressure",
        "Evaporative system vapor pressure",
        |o| o.evap_system_vapor_pressure(),
    ),
    ("commanded_egr", "Commanded EGR", |o| o.commanded_egr()),
    ("egr_error", "EGR error", |o| o.egr_error()),
    ("boost_gauge_pressure", "Boost gauge pressure", |o| {
        o.boost_guage_pressure()
    }),
    ("turbocharger_rpm", "Turbocharger speed", |o| {
        o.turbocharger_rpm()
    }),
    ("engine_oil_pressure", "Engine oil pressure", |o| {
        o.engine_oil_pressure()
    }),
    ("engine_oil_life", "Engine oil life remaining", |o| {
        o.engine_oil_life()
    }),
    (
        "driver_demand_torque",
        "Driver's demand engine torque",
        |o| o.drivers_demand_engine_torque(),
    ),
    ("actual_engine_torque", "Actual engine torque", |o| {
        o.actual_engine_torque()
    }),
    ("reference_engine_torque", "Engine reference torque", |o| {
        o.reference_engine_torque()
    }),
    ("engine_runtime", "Time since engine start", |o| {
        o.engine_runtime()
    }),
    ("odometer", "Odometer", |o| o.odometer()),
    (
        "distance_with_mil_on",
        "Distance travelled with the check engine light on",
        |o| o.distance_traveled_with_mil(),
    ),
    (
        "distance_since_codes_cleared",
        "Distance travelled since trouble codes were cleared",
        |o| o.distance_traveled_since_codes_cleared(),
    ),
    (
        "warm_ups_since_codes_cleared",
        "Warm-ups since trouble codes were cleared",
        |o| o.warm_ups_since_codes_cleared(),
    ),
];

fn scalar_json(name: &str, scalar: Scalar) -> Value {
    if scalar.unit == Unit::NoData {
        return json!({ "name": name, "available": false });
    }

    json!({
        "name": name,
        "available": true,
        "value": scalar.value,
        "unit": scalar.unit.as_str(),
    })
}

fn pretty(value: Value) -> String {
    serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

/// Keeps the app's background polling off the adapter while a tool runs.
struct PausePolling;

impl PausePolling {
    fn new() -> Self {
        PAUSE_OBD_COUNT.fetch_add(1, Ordering::Relaxed);
        Self
    }
}

impl Drop for PausePolling {
    fn drop(&mut self) {
        PAUSE_OBD_COUNT.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Deserialize, JsonSchema)]
pub struct ReadSensorsArgs {
    /// Sensor names to read, as returned by `list_sensors`
    /// (for example `["engine_speed", "coolant_temp"]`).
    pub names: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct RawCommandArgs {
    /// The command exactly as it would be typed into an ELM327 terminal,
    /// for example `0105`, `221234` or `ATRV`.
    pub command: String,
}

/// The MCP server handler. One instance is created per agent session; they
/// all share the same [`McpContext`].
#[derive(Clone)]
pub struct ObdMcp {
    context: McpContext,
    tool_router: ToolRouter<Self>,
}

impl ObdMcp {
    pub fn new(context: McpContext) -> Self {
        Self {
            context,
            tool_router: Self::tool_router(),
        }
    }

    /// Runs `work` against the app's active connection on a blocking thread.
    ///
    /// Serial I/O blocks, so it must stay off the async runtime. A panic in
    /// `work` is caught while the lock is still held, so it cannot poison the
    /// mutex the rest of the app relies on.
    async fn with_obd<T, F>(&self, work: F) -> Result<T, String>
    where
        T: Send + 'static,
        F: FnOnce(&mut OBD) -> Result<T, String> + Send + 'static,
    {
        let obd = (self.context.obd)().ok_or_else(|| NOT_CONNECTED.to_string())?;

        let joined = tokio::task::spawn_blocking(move || {
            let _pause = PausePolling::new();
            let mut obd = obd.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

            if !obd.is_connected() {
                return Err(NOT_CONNECTED.to_string());
            }

            catch_unwind(AssertUnwindSafe(|| work(&mut obd))).unwrap_or_else(|_| {
                Err("OBDium hit an internal error while talking to the vehicle.".to_string())
            })
        })
        .await;

        joined.unwrap_or_else(|err| Err(format!("The vehicle request did not complete: {err}")))
    }
}

#[tool_router]
impl ObdMcp {
    #[tool(
        description = "Check whether OBDium is connected to a vehicle, and on which serial port, baud rate and OBD-II protocol. Call this first.",
        annotations(read_only_hint = true)
    )]
    async fn connection_status(&self) -> Result<String, String> {
        let writes_allowed = self.context.writes_allowed();

        let Some(obd) = (self.context.obd)() else {
            return Ok(pretty(json!({
                "connected": false,
                "writes_allowed": writes_allowed,
                "hint": NOT_CONNECTED,
            })));
        };

        let status = tokio::task::spawn_blocking(move || {
            let obd = obd.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            json!({
                "connected": obd.is_connected(),
                "vehicle_responding": obd.vehicle_responding(),
                "serial_port": obd.serial_port_name(),
                "baud_rate": obd.serial_port_baud_rate(),
                "protocol_number": obd.get_protocol_number(),
                "writes_allowed": writes_allowed,
            })
        })
        .await
        .map_err(|err| err.to_string())?;

        Ok(pretty(status))
    }

    #[tool(
        description = "Read the vehicle's VIN from the ECU and decode it into make, model, model year and manufacturer. Also reports the OBD-II protocol in use.",
        annotations(read_only_hint = true)
    )]
    async fn get_vehicle_info(&self) -> Result<String, String> {
        self.with_obd(|obd| {
            let protocol = obd.get_protocol_name().ok();

            let Some(vin) = obd.get_vin() else {
                return Ok(pretty(json!({
                    "vin": null,
                    "protocol": protocol,
                    "note": "The vehicle did not report a VIN.",
                })));
            };

            Ok(pretty(json!({
                "vin": vin.get_vin(),
                "make": vin.get_vehicle_make().ok(),
                "model": vin.get_vehicle_model().ok(),
                "model_year": vin.get_model_year().ok(),
                "manufacturer": vin.get_vehicle_manufacturer().ok(),
                "protocol": protocol,
            })))
        })
        .await
    }

    #[tool(
        description = "Read diagnostic trouble codes (DTCs): whether the check engine light is on, plus stored and permanent codes with their descriptions.",
        annotations(read_only_hint = true)
    )]
    async fn read_trouble_codes(&self) -> Result<String, String> {
        self.with_obd(|obd| {
            let check_engine_light = obd.has_check_engine_light();
            let stored = obd.get_trouble_codes();
            let permanent = obd.get_permanant_trouble_codes();

            let codes: Vec<Value> = stored
                .into_iter()
                .chain(permanent)
                .map(|code| {
                    json!({
                        "code": code.dtc,
                        "description": code.description,
                        "system": code.category.as_str(),
                        "permanent": code.permanant,
                    })
                })
                .collect();

            Ok(pretty(json!({
                "check_engine_light": check_engine_light,
                "count": codes.len(),
                "codes": codes,
            })))
        })
        .await
    }

    #[tool(
        description = "Read emissions readiness monitor status: which on-board self tests the vehicle supports and whether each has completed since codes were last cleared.",
        annotations(read_only_hint = true)
    )]
    async fn get_readiness_tests(&self) -> Result<String, String> {
        self.with_obd(|obd| {
            let common = obd.get_common_tests_status();
            let advanced = obd.get_advanced_tests_status();

            let tests: Vec<Value> = common
                .iter()
                .chain(advanced.iter())
                .map(|test| {
                    json!({
                        "name": test.name,
                        "available": test.available,
                        "complete": test.complete,
                    })
                })
                .collect();

            Ok(pretty(json!({ "tests": tests })))
        })
        .await
    }

    #[tool(
        description = "List the sensor names that read_sensors accepts. Does not talk to the vehicle; a listed sensor may still be unsupported by this particular car.",
        annotations(read_only_hint = true)
    )]
    async fn list_sensors(&self) -> String {
        let sensors: Vec<Value> = SENSORS
            .iter()
            .map(|(name, description, _)| json!({ "name": name, "description": description }))
            .collect();

        pretty(json!({ "sensors": sensors }))
    }

    #[tool(
        description = "Read live values for one or more sensors by name (see list_sensors). Each result has a value and unit, or available=false if the vehicle does not report that sensor. Each sensor is a separate request to the car, so ask only for what you need.",
        annotations(read_only_hint = true)
    )]
    async fn read_sensors(
        &self,
        Parameters(ReadSensorsArgs { names }): Parameters<ReadSensorsArgs>,
    ) -> Result<String, String> {
        if names.is_empty() {
            return Err("Pass at least one sensor name. Call list_sensors to see them.".into());
        }

        let mut readers: Vec<(String, SensorFn)> = Vec::with_capacity(names.len());
        let mut unknown = Vec::new();
        for name in names {
            match SENSORS.iter().find(|(known, _, _)| *known == name) {
                Some((_, _, reader)) => readers.push((name, *reader)),
                None => unknown.push(name),
            }
        }

        if !unknown.is_empty() {
            return Err(format!(
                "Unknown sensor name(s): {}. Call list_sensors to see the valid names.",
                unknown.join(", ")
            ));
        }

        self.with_obd(move |obd| {
            let readings: Vec<Value> = readers
                .into_iter()
                .map(|(name, reader)| scalar_json(&name, reader(obd)))
                .collect();

            Ok(pretty(json!({ "readings": readings })))
        })
        .await
    }

    #[tool(
        description = "List which service 01 (live data) PIDs each ECU in the vehicle reports as supported, as hex PID numbers grouped by ECU.",
        annotations(read_only_hint = true)
    )]
    async fn list_supported_pids(&self) -> Result<String, String> {
        self.with_obd(|obd| {
            let supported = obd.get_service_supported_pids("01");
            Ok(pretty(
                json!({ "service": "01", "supported_pids_by_ecu": supported }),
            ))
        })
        .await
    }

    #[tool(
        description = "Clear all stored diagnostic trouble codes and turn off the check engine light. This also erases freeze frame data and resets every readiness monitor, which can make the car fail an emissions inspection until it has been driven enough to re-run them. Only call this when the user has explicitly asked for codes to be cleared.",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    async fn clear_trouble_codes(&self) -> Result<String, String> {
        if !self.context.writes_allowed() {
            return Err(WRITES_DISABLED.into());
        }

        self.with_obd(|obd| {
            obd.clear_trouble_codes()
                .map(|_| "Trouble codes cleared.".to_string())
                .map_err(|err| err.to_string())
        })
        .await
    }

    #[tool(
        description = "Send a raw command to the ELM327 adapter and return the raw reply, for manufacturer-specific requests (for example mode 22) that the other tools do not cover. Raw commands can change adapter or vehicle state, so only send ones you understand.",
        annotations(read_only_hint = false, destructive_hint = true)
    )]
    async fn send_raw_command(
        &self,
        Parameters(RawCommandArgs { command }): Parameters<RawCommandArgs>,
    ) -> Result<String, String> {
        if !self.context.writes_allowed() {
            return Err(WRITES_DISABLED.into());
        }

        let command = command.trim().to_string();
        if command.is_empty() {
            return Err("The command is empty.".into());
        }

        self.with_obd(move |obd| {
            obd.send_command(&mut Command::new_arb(&command))
                .map_err(|err| err.to_string())?;

            let response = obd.get_pid_response().map_err(|err| err.to_string())?;
            Ok(response
                .raw_response()
                .unwrap_or_else(|| "(no response)".to_string())
                .replace('\n', " "))
        })
        .await
    }
}

/// Name the agent gave for itself, falling back to its HTTP User-Agent.
fn client_name(context: &RequestContext<RoleServer>) -> Option<String> {
    if let Some(info) = context.peer.peer_info() {
        let name = info.client_info.name.trim();
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }

    context
        .extensions
        .get::<http::request::Parts>()
        .and_then(|parts| parts.headers.get(http::header::USER_AGENT))
        .and_then(|value| value.to_str().ok())
        .map(|agent| agent.to_string())
}

/// Reduces a tool response to (succeeded, short text) for the activity feed.
fn summarize(response: &Result<CallToolResponse, ErrorData>) -> (bool, String) {
    let (ok, text) = match response {
        Ok(CallToolResponse::Complete(result)) => {
            let text = serde_json::to_value(result)
                .ok()
                .and_then(|value| {
                    value["content"].as_array().map(|blocks| {
                        blocks
                            .iter()
                            .filter_map(|block| block["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                })
                .unwrap_or_default();

            (result.is_error != Some(true), text)
        }
        Ok(_) => (true, String::new()),
        Err(err) => (false, err.message.to_string()),
    };

    if text.chars().count() > RESULT_PREVIEW_CHARS {
        let shortened: String = text.chars().take(RESULT_PREVIEW_CHARS).collect();
        (ok, format!("{shortened}…"))
    } else {
        (ok, text)
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for ObdMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("obdium", env!("CARGO_PKG_VERSION")))
            .with_instructions(
                "OBDium gives you live access to a vehicle through an ELM327 OBD-II adapter \
                 that the user has connected in the OBDium desktop app. Start with \
                 connection_status. Use read_trouble_codes and get_readiness_tests for \
                 diagnosis and read_sensors for live data. Every request goes to a real car \
                 over a slow serial link, so read only what you need. The user can see every \
                 tool call you make.",
            )
    }

    /// Wraps every tool call so the app can show what the agent is doing.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let id = NEXT_ACTIVITY_ID.fetch_add(1, Ordering::Relaxed);
        let started = Instant::now();

        let mut activity = Activity {
            id,
            phase: ActivityPhase::Started,
            tool: request.name.to_string(),
            client: client_name(&context),
            arguments: request
                .arguments
                .clone()
                .map(Value::Object)
                .unwrap_or(Value::Null),
            ok: None,
            duration_ms: None,
            result: None,
            timestamp_ms: now_ms(),
        };
        (self.context.activity)(activity.clone());

        let call = ToolCallContext::new(self, request, context);
        let response = self.tool_router.call(call).await;

        let (ok, result) = summarize(&response);
        activity.phase = ActivityPhase::Finished;
        activity.ok = Some(ok);
        activity.duration_ms = Some(started.elapsed().as_millis() as u64);
        activity.result = Some(result);
        activity.timestamp_ms = now_ms();
        (self.context.activity)(activity);

        response
    }
}
