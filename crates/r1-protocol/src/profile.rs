use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::dpi::DpiConfig;
use crate::error::ProtocolError;
use crate::keymap::Keymap;
use crate::macros::MacroSequence;
use crate::power::{PollingRate, PowerAndLightConfig};

mod slot_map_serde {
    use super::*;

    pub fn serialize<S>(map: &BTreeMap<u8, MacroSequence>, ser: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let str_map: BTreeMap<String, &MacroSequence> =
            map.iter().map(|(k, v)| (k.to_string(), v)).collect();
        str_map.serialize(ser)
    }

    pub fn deserialize<'de, D>(de: D) -> Result<BTreeMap<u8, MacroSequence>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let str_map = BTreeMap::<String, MacroSequence>::deserialize(de)?;
        let mut out = BTreeMap::new();
        for (k, v) in str_map {
            let slot: u8 = k
                .parse()
                .map_err(|_| serde::de::Error::custom(format!("invalid macro slot key '{k}'")))?;
            out.insert(slot, v);
        }
        Ok(out)
    }
}

/// Complete Attack Shark R1 mouse profile serializable to TOML or JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseProfile {
    pub name: String,
    pub polling_rate: PollingRate,
    pub dpi: DpiConfig,
    pub power_and_light: PowerAndLightConfig,
    pub keymap: Keymap,
    /// Optional onboard macros keyed by 1-based slot (`1..=18`).
    #[serde(default, with = "slot_map_serde")]
    pub macros: BTreeMap<u8, MacroSequence>,
}

impl Default for MouseProfile {
    fn default() -> Self {
        Self {
            name: "Default".to_owned(),
            polling_rate: PollingRate::Hz1000,
            dpi: DpiConfig::default(),
            power_and_light: PowerAndLightConfig::default(),
            keymap: Keymap::default(),
            macros: BTreeMap::new(),
        }
    }
}

impl MouseProfile {
    /// Validate every sub-configuration and macro slot inside the profile.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        self.dpi.validate()?;
        self.power_and_light.validate()?;
        for binding in &self.keymap.slots {
            binding.validate()?;
        }
        for (&slot, seq) in &self.macros {
            if !(1..=18).contains(&slot) {
                return Err(ProtocolError::InvalidMacroSlot(slot));
            }
            seq.validate()?;
        }
        Ok(())
    }

    /// Serialize to TOML string.
    pub fn to_toml_string(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }

    /// Deserialize from TOML string and validate.
    pub fn from_toml_str(s: &str) -> Result<Self, ProfileLoadError> {
        let profile: Self = toml::from_str(s)?;
        profile.validate()?;
        Ok(profile)
    }
}

/// Error loading and validating a [`MouseProfile`] from TOML.
#[derive(Debug, thiserror::Error)]
pub enum ProfileLoadError {
    #[error("failed to parse profile TOML: {0}")]
    Toml(#[from] toml::de::Error),
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
}
