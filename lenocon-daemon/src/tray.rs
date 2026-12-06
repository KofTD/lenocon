use ksni::Tray;
use ksni::menu::{MenuItem, RadioGroup, RadioItem, StandardItem};
use lenocon_core::{Battery, ChargeType};
use log::error;
use tokio::sync::mpsc;

use crate::config::Config;

#[derive(Debug)]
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

    /// Re-reads the sysfs attribute, re-detecting the battery when needed.
    /// Returns `true` if the refresh failed.
    fn sync_battery(&mut self) -> bool {
        match self.battery.as_mut().map(Battery::update) {
            Some(Ok(())) => false,
            Some(Err(error)) => {
                error!("Failed to refresh battery state: {error}");
                self.battery = Self::read_battery();
                true
            }
            None => {
                self.battery = Self::read_battery();
                true
            }
        }
    }

    pub fn update_status(&mut self) {
        self.sync_battery();
    }

    /// Polls the battery and, if anything changed, returns a line to log.
    pub fn poll(&mut self) -> Option<String> {
        let previous = self.current_charge_type();
        if self.sync_battery() {
            return None;
        }
        let current = self.current_charge_type();
        (current != previous).then(|| match current {
            Some(charge_type) => format!("Battery charge type is now {}", charge_type.label()),
            None => "Battery charge type is unavailable".to_owned(),
        })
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

    fn disabled_item(label: &str) -> MenuItem<Self> {
        StandardItem {
            label: label.to_owned(),
            enabled: false,
            ..Default::default()
        }
        .into()
    }

    /// A radio submenu listing only the modes the battery currently offers.
    fn charge_type_submenu(&self) -> MenuItem<Self> {
        let battery = self.battery.as_ref().expect("caller checked for battery");
        let supported = battery.supported().to_vec();
        let selected = supported
            .iter()
            .position(|charge_type| *charge_type == battery.charge_type())
            .unwrap_or(usize::MAX);

        let options = supported
            .iter()
            .map(|charge_type| RadioItem {
                label: charge_type.label().to_owned(),
                enabled: !self.change_pending,
                ..Default::default()
            })
            .collect();

        RadioGroup {
            selected,
            select: Box::new(move |tray: &mut Self, index: usize| {
                if let Some(charge_type) = supported.get(index).copied() {
                    tray.request_charge_type(charge_type);
                }
            }),
            options,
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
        let mut items: Vec<MenuItem<Self>> =
            vec![Self::disabled_item(&self.title()), MenuItem::Separator];

        if self.change_pending {
            items.push(Self::disabled_item("Waiting for authorization…"));
        } else if let Some(error) = &self.last_error {
            items.push(Self::disabled_item(&format!("Error: {error}")));
        }

        match &self.battery {
            Some(_) => items.push(self.charge_type_submenu()),
            None => items.push(Self::disabled_item("Battery unavailable")),
        }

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
