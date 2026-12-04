//! Preserve raw RuleVersion at BOTH wrapper and core request levels.
use serde::Deserialize;
use serde_json::value::RawValue;
pub(crate) enum Request {
    Core(super::service::Request),
    Kill {
        resource_id: String,
        expected_epoch: u64,
        enabled: bool,
    },
    KillRead {
        resource_id: String,
    },
}
impl<'de> Deserialize<'de> for Request {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        enum Op {
            #[serde(rename = "automation")]
            Automation,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            op: Op,
            command: Box<RawValue>,
        }
        #[derive(Deserialize)]
        struct Probe {
            kind: String,
        }
        let Wire {
            op: Op::Automation,
            command,
        } = Wire::deserialize(d)?;
        let probe: Probe = serde_json::from_str(command.get()).map_err(serde::de::Error::custom)?;
        match probe.kind.as_str() {
            "kill" => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Kill {
                    kind: String,
                    resource_id: String,
                    expected_epoch: u64,
                    enabled: bool,
                }
                let Kill {
                    kind: _,
                    resource_id,
                    expected_epoch,
                    enabled,
                } = serde_json::from_str(command.get()).map_err(serde::de::Error::custom)?;
                Ok(Self::Kill {
                    resource_id,
                    expected_epoch,
                    enabled,
                })
            }
            "kill_read" => {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Read {
                    kind: String,
                    resource_id: String,
                }
                let Read {
                    kind: _,
                    resource_id,
                } = serde_json::from_str(command.get()).map_err(serde::de::Error::custom)?;
                Ok(Self::KillRead { resource_id })
            }
            _ => serde_json::from_str(command.get())
                .map(Self::Core)
                .map_err(serde::de::Error::custom),
        }
    }
}
