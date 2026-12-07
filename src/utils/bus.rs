use serde::{Deserialize, Serialize};
use zbus::{OwnedObjectPath, Result, Type, proxy};

#[derive(Deserialize, Serialize, Type, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
#[zbus(signature = "s")]
pub enum UnitFileState {
    Enabled,
    EnabledRuntime,
    Linked,
    LinkedRuntime,
    Masked,
    MaskedRuntime,
    Static,
    Disabled,
    Invalid,

    #[serde(untagged)]
    Other(String),
}

#[derive(Deserialize, Serialize, Type, PartialEq, Debug)]
#[serde(rename_all = "kebab-case")]
#[zbus(signature = "s")]
pub enum ActiveState {
    Active,
    Reloading,
    Inactive,
    Failed,
    Activating,
    Deactivating,
}

#[proxy(
    interface = "org.freedesktop.systemd1.Unit",
    default_service = "org.freedesktop.systemd1",
    default_path = "/org/freedesktop/systemd1/unit/e_2dimzo_2eservice"
)]
pub trait EImzoUnit {
    fn start(&self, mode: &str) -> Result<OwnedObjectPath>;

    fn stop(&self, mode: &str) -> Result<OwnedObjectPath>;

    #[zbus(property)]
    fn unit_file_state(&self) -> Result<UnitFileState>;

    #[zbus(property)]
    fn active_state(&self) -> Result<ActiveState>;
}
