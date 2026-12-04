use ksni::Tray;
use ksni::menu::{MenuItem, StandardItem};
use lenocon_core::{Battery, ChargeType};
use log::error;
use tokio::sync::mpsc;

use crate::config::Config;

pub enum TrayEvent {
    ChangeChargeType(ChargeType),
    Quit,
}

pub struct LenoconTray {
    config: Config,
    battery: Option<Battery>,
    change_pending: bool,
    last_error: Option<String>,
    tx: mpsc::UnboundedSender<TrayEvent>,
}

impl LenoconTray {
    pub fn new(config: Config, tx: mpsc::UnboundedSender<TrayEvent>) -> Self {
        Self {
            config,
            battery: Self::read_battery(),
            change_pending: false,
            last_error: None,
            tx,
        }
    }

    fn read_battery() -> Option<Battery> {
        Battery::new()
            .inspect_err(|error| error!("Failed to initialize battery: {error}"))
            .ok()
    }

    pub fn update_status(&mut self) {
        let update_result = self.battery.as_mut().map(Battery::update);
        match update_result {
            Some(Ok(())) => {}
            Some(Err(error)) => {
                error!("Failed to refresh battery state: {error}");
                self.battery = Self::read_battery();
            }
            None => self.battery = Self::read_battery(),
        }
    }

    pub fn finish_change(&mut self, error: Option<String>) {
        self.change_pending = false;
        self.last_error = error;
        self.update_status();
    }

    fn current_charge_type(&self) -> Option<ChargeType> {
        self.battery.as_ref().map(Battery::charge_type)
    }

    fn request_charge_type(&mut self, charge_type: ChargeType) {
        if self.change_pending {
            return;
        }
        match self.tx.send(TrayEvent::ChangeChargeType(charge_type)) {
            Ok(()) => {
                self.change_pending = true;
                self.last_error = None;
            }
            Err(error) => {
                error!("Failed to dispatch charge type change: {error}");
                self.last_error = Some("Internal error: could not dispatch request".into());
            }
        }
    }

    fn charge_type_item(&self, charge_type: ChargeType) -> MenuItem<Self> {
        let selected = self.current_charge_type() == Some(charge_type);
        let label = if selected {
            charge_type.label().to_owned()
        } else {
            charge_type.label().to_owned()
        };
        let enabled = self.battery.is_some() && !self.change_pending;

        StandardItem {
            label,
            enabled,
            activate: Box::new(move |tray: &mut Self| tray.request_charge_type(charge_type)),
            ..Default::default()
        }
        .into()
    }
}

impl Tray for LenoconTray {
    fn id(&self) -> String {
        env!("CARGO_PKG_NAME").to_owned()
    }

    fn icon_name(&self) -> String {
        self.config.icon_for(self.current_charge_type()).to_owned()
    }

    fn title(&self) -> String {
        if self.change_pending {
            return "Changing charge type…".to_owned();
        }
        match self.current_charge_type() {
            Some(charge_type) => format!("Charge type: {}", charge_type.label()),
            None => "Battery charge type unavailable".to_owned(),
        }
    }

    fn menu_about_to_show(&mut self) {
        self.update_status();
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: self.title(),
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
        ];

        if self.change_pending {
            items.push(
                StandardItem {
                    label: "Waiting for authorization…".to_owned(),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
            );
        } else if let Some(error) = &self.last_error {
            items.push(
                StandardItem {
                    label: format!("Error: {error}"),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
            );
        } else if self.battery.is_none() {
            items.push(
                StandardItem {
                    label: "Battery unavailable".to_owned(),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
            );
        }

        items.push(self.charge_type_item(ChargeType::Fast));
        items.push(self.charge_type_item(ChargeType::Standard));
        items.push(self.charge_type_item(ChargeType::LongLife));

        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "Refresh".to_owned(),
                icon_name: "view-refresh".to_owned(),
                activate: Box::new(|tray: &mut Self| tray.update_status()),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: "Quit".to_owned(),
                icon_name: "application-exit".to_owned(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.tx.send(TrayEvent::Quit);
                }),
                ..Default::default()
            }
            .into(),
        );

        items
    }
}
