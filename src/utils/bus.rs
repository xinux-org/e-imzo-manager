use zbus::{Connection, OwnedObjectPath, Result, proxy};

#[proxy(
    interface = "org.freedesktop.systemd1.Unit",
    default_service = "org.freedesktop.systemd1",
    default_path = "/org/freedesktop/systemd1/unit/e_2dimzo_2eservice"
)]
pub trait EImzoUnit {
    /// Start method
    fn start(&self, mode: &str) -> Result<OwnedObjectPath>;

    /// Stop method
    fn stop(&self, mode: &str) -> Result<OwnedObjectPath>;

    /// UnitFileState property
    #[zbus(property)]
    fn unit_file_state(&self) -> Result<String>;

    /// ActiveState property
    #[zbus(property)]
    fn active_state(&self) -> Result<String>;
}

async fn asdfasfas() -> Result<()> {
    let connection = Connection::session().await?;

    let proxy = EImzoUnitProxy::new(&connection).await?;

    // let mut stream = proxy.receive_log_level_changed().await;
    // while let Some(v) = stream.next().await {
    //     println!("LogLevel changed: {:?}", v.get().await);
    // }

    Ok(())
}
