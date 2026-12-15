use crate::{
    action_register,
    config::{APP_ID, PROFILE},
    shortcut_register, shortcut_register_ws,
    ui::{
        about::AboutDialog,
        alert::{ToggleServiceDialog, ToggleServiceDialogMsg},
        awesome::AwesomeModel,
        localhost::Localhost,
        select_mode::{SelectModeInit, SelectModeMsg, SelectModePage, SelectModeStack},
        shortcuts::{Shortcut, ShortcutsDialog, ShortcutsDialogInit},
        welcome::{WelcomeModel, WelcomeModelInit},
    },
    utils::{
        bus::{ActiveState, EImzoUnitProxy, UnitFileState},
        check_online,
    },
};
use futures_util::stream::StreamExt;
use gettextrs::gettext;
use relm4::{
    AsyncComponentSender, Component, ComponentController, Controller, SharedState,
    actions::{AccelsPlus, RelmAction, RelmActionGroup},
    adw::{self, prelude::*},
    component::{AsyncComponent, AsyncComponentParts},
    gtk::{self, gio, glib},
    main_application,
    prelude::{AsyncComponentController, AsyncController},
};
use std::{convert::identity, time::Duration};

#[derive(Debug, Clone)]
pub enum Page {
    Welcome,
    SelectMode,
}

pub struct App {
    service_active: bool,
    page: Page,
    welcome_page: AsyncController<WelcomeModel>,
    select_mode_page: AsyncController<SelectModePage>,
    toggle_service_dialog: Controller<ToggleServiceDialog>,
    tooltip_text: String,
    service_installed: bool,
    service: gtk::Button,
    service_limiter: bool,
    offline_banner: adw::Banner,
}

#[derive(Debug)]
pub enum AppMsg {
    Quit,
    SelectMode(SelectModeMsg),
    StartAndStopService,
    RefreshService(bool),
    ShowMessage(String),
    ServiceLimiter(bool),
    CheckNetwork,
}

#[derive(Debug)]
pub enum AppCommandOutput {
    RefreshService(bool),
    ShowOfflineBanner(bool),
}

pub static EIMZO_UNIT_PROXY_STATE: SharedState<Option<EImzoUnitProxy<'_>>> = SharedState::new();

#[relm4::component(pub, async)]
impl AsyncComponent for App {
    type Init = ();
    type Input = AppMsg;
    type Output = ();
    type Widgets = AppWidgets;
    type CommandOutput = AppCommandOutput;

    menu! {
        primary_menu: {
            section! {
                &gettext("Awesome E-IMZO") => AwesomeAction,
                &gettext("Open https://127.0.0.1:64443/") => LocalhostAction,
                &gettext("Keyboard") => ShortcutsAction,
                &gettext("About E-IMZO Manager") => AboutAction,
            }
        }
    }
    view! {
        #[root]
        main_window = adw::ApplicationWindow::new(&main_application()) {
            // set_visible: true,
            set_size_request: (360, 550),
            set_default_size: (400, 600),

            connect_close_request[sender] => move |_| {
                sender.input(AppMsg::Quit);
                glib::Propagation::Stop
            },

            add_css_class?: if PROFILE == "Devel" {
                    Some("devel")
            } else {
                None
            },
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_vexpand: true,
                set_hexpand: true,

                adw::HeaderBar {
                    pack_start = &gtk::Button {
                        set_tooltip_text: Some(&gettext("Add key")),
                        set_icon_name: "list-add-symbolic",
                        add_css_class: "flat",
                        connect_clicked => AppMsg::SelectMode(SelectModeMsg::OpenFile),
                        #[watch]
                        set_visible: matches!(model.page, Page::SelectMode),
                    },

                    #[name(service)]
                    pack_start = &gtk::Button {
                        #[watch]
                        set_tooltip_text: Some(&model.tooltip_text),
                        #[watch]
                        set_visible: model.service_installed,
                        add_css_class: "service-button",
                        connect_clicked => AppMsg::StartAndStopService,
                        #[watch]
                        set_sensitive: !model.service_limiter,
                    },

                    pack_end = &gtk::MenuButton {
                        set_icon_name: "open-menu-symbolic",
                        set_menu_model: Some(&primary_menu),
                    }
                },

                #[name = "offline_banner"]
                adw::Banner {
                    set_title: "No internet connection",
                    set_revealed: false,
                    set_button_label: Some("Refresh"),
                    connect_button_clicked => AppMsg::CheckNetwork,
                },

                match model.page {
                    Page::Welcome => gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_vexpand: true,
                        set_hexpand: true,
                        append: model.welcome_page.widget()
                    },
                    Page::SelectMode => gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_vexpand: true,
                        set_hexpand: true,
                        append: model.select_mode_page.widget()
                    },
                }  -> {
                  set_transition_type: gtk::StackTransitionType::SlideLeftRight,
                },
            },
        },
    }

    async fn init(
        _init: Self::Init,
        root: Self::Root,
        sender: AsyncComponentSender<Self>,
    ) -> AsyncComponentParts<Self> {
        if let Ok(connection) = zbus::Connection::session().await
            && let Ok(proxy) = EImzoUnitProxy::new(&connection).await
        {
            *EIMZO_UNIT_PROXY_STATE.write() = Some(proxy);
        }

        let mut service_active = false;
        let mut service_installed = false;

        if let Some(proxy) = EIMZO_UNIT_PROXY_STATE.read().as_ref() {
            if let Ok(active_state) = proxy.active_state().await {
                service_active = active_state == ActiveState::Active;
            }

            if let Ok(unit_state) = proxy.unit_file_state().await {
                service_installed =
                    matches!(unit_state, UnitFileState::Enabled | UnitFileState::Static);
            }
        }

        let page: Page = if service_active {
            Page::SelectMode
        } else {
            Page::Welcome
        };

        let toggle_service_dialog = ToggleServiceDialog::builder()
            .launch(root.to_owned().upcast())
            .forward(sender.input_sender(), identity);

        let welcome_page = WelcomeModel::builder()
            .launch(WelcomeModelInit { service_installed })
            .forward(sender.input_sender(), identity);

        let select_mode_page = SelectModePage::builder()
            .launch(SelectModeInit { service_active })
            .forward(sender.input_sender(), identity);

        let tooltip_text = if service_active {
            gettext("Service is ON - Click to stop")
        } else {
            gettext("Service is OFF - Click to start")
        };

        let mut model = Self {
            service_active,
            page,
            toggle_service_dialog,
            welcome_page,
            select_mode_page,
            tooltip_text,
            service_installed,
            service: gtk::Button::new(),
            service_limiter: false,
            offline_banner: adw::Banner::default(),
        };

        let widgets = view_output!();

        let service = widgets.service.to_owned();
        let offline_banner = widgets.offline_banner.to_owned();

        model.service = service;
        model.offline_banner = offline_banner;

        widgets.load_window_size();
        model.setup_shortcuts(root, &sender, &widgets);

        sender.input(AppMsg::CheckNetwork);

        if let Some(proxy) = EIMZO_UNIT_PROXY_STATE.read().as_ref() {
            let proxy = proxy.clone();
            sender.command(|sender, shutdown| async move {
                shutdown
                    .register(async {
                        let mut active_state_stream = proxy.receive_active_state_changed().await;
                        while let Some(property) = active_state_stream.next().await {
                            if let Ok(active_state) = property.get().await {
                                sender.emit(AppCommandOutput::RefreshService(
                                    active_state == ActiveState::Active,
                                ));
                            }
                        }
                    })
                    .drop_on_shutdown()
                    .await;
            });
        }

        AsyncComponentParts { model, widgets }
    }

    async fn update(
        &mut self,
        message: Self::Input,
        sender: AsyncComponentSender<Self>,
        _root: &Self::Root,
    ) {
        match message {
            AppMsg::Quit => {
                main_application().quit();
            }
            AppMsg::SelectMode(msg) => {
                self.select_mode_page.emit(msg);
            }
            AppMsg::StartAndStopService => {
                if self.service_limiter {
                    return;
                }
                self.service_limiter = true;

                if self.service_active {
                    let _ = std::process::Command::new("systemctl")
                        .arg("stop")
                        .arg("--user")
                        .arg("e-imzo.service")
                        .status();
                    sender.input(AppMsg::ShowMessage(
                        gettext("E-IMZO service stopped").to_string(),
                    ));
                } else {
                    let _ = std::process::Command::new("systemctl")
                        .arg("start")
                        .arg("--user")
                        .arg("e-imzo.service")
                        .status();

                    sender.input(AppMsg::ShowMessage(
                        gettext("E-IMZO service started").to_string(),
                    ));

                    self.select_mode_page
                        .emit(SelectModeMsg::SetFileLoadedState(SelectModeStack::Loading));

                    self.select_mode_page
                        .emit(SelectModeMsg::RefreshCertificates);
                }
                glib::timeout_add_local_once(Duration::from_millis(1650), move || {
                    sender.input(AppMsg::ServiceLimiter(false));
                });
            }
            AppMsg::RefreshService(active) => {
                self.service_active = active;
                if active {
                    self.service.remove_css_class("off");
                    self.service.add_css_class("on");
                    self.page = Page::SelectMode;
                    self.tooltip_text = gettext("Service is ON - Click to stop");
                } else {
                    self.service.remove_css_class("on");
                    self.service.add_css_class("off");
                    self.page = Page::Welcome;
                    self.tooltip_text = gettext("Service is OFF - Click to start");
                }
            }
            AppMsg::ShowMessage(text) => {
                self.toggle_service_dialog
                    .emit(ToggleServiceDialogMsg::SetHeading(text));
                self.toggle_service_dialog
                    .widget()
                    .present(relm4::main_application().active_window().as_ref());
            }
            AppMsg::ServiceLimiter(is_clicable) => self.service_limiter = is_clicable,
            AppMsg::CheckNetwork => {
                sender.command(|sender, shutdown_receiver| async move {
                    shutdown_receiver
                        .register(async {
                            sender.send(AppCommandOutput::ShowOfflineBanner(false));

                            let online = check_online().await;

                            sender.send(AppCommandOutput::ShowOfflineBanner(!online));
                        })
                        .drop_on_shutdown()
                        .await;
                });
            }
        }
    }

    async fn update_cmd(
        &mut self,
        message: Self::CommandOutput,
        sender: AsyncComponentSender<Self>,
        _root: &Self::Root,
    ) {
        match message {
            AppCommandOutput::RefreshService(active) => {
                sender.input_sender().emit(AppMsg::RefreshService(active));
            }
            AppCommandOutput::ShowOfflineBanner(revealed) => {
                self.offline_banner.set_revealed(revealed);
            }
        }
    }

    fn shutdown(&mut self, widgets: &mut Self::Widgets, _output: relm4::Sender<Self::Output>) {
        widgets.save_window_size();
    }
}

impl AppWidgets {
    fn save_window_size(&self) -> Result<(), glib::BoolError> {
        let settings = gio::Settings::new(APP_ID);
        let (width, height) = self.main_window.default_size();
        settings.set_int("window-width", width)?;
        settings.set_int("window-height", height)?;
        settings.set_boolean("is-maximized", self.main_window.is_maximized())?;
        Ok(())
    }

    fn load_window_size(&self) {
        let settings = gio::Settings::new(APP_ID);
        let width = settings.int("window-width");
        let height = settings.int("window-height");
        let is_maximized = settings.boolean("is-maximized");
        self.main_window.set_default_size(width, height);
        if is_maximized {
            self.main_window.maximize();
        }
    }
}
impl App {
    pub fn setup_shortcuts(
        &mut self,
        root: adw::ApplicationWindow,
        sender: &AsyncComponentSender<Self>,
        widgets: &<Self as AsyncComponent>::Widgets,
    ) {
        let mut actions = RelmActionGroup::<WindowActionGroup>::new();
        let app = root.application().unwrap();
        let mut shortcuts = vec![];

        shortcut_register_ws!(
            (app, shortcuts, actions, sender),
            gettext("Quit") => "<Control>q",
            QuitAction => AppMsg::Quit
        );

        shortcut_register_ws!(
            (app, shortcuts, actions, sender),
            gettext("Start/Stop Service") => "<Control>r",
            StartAndStopServiceAction => AppMsg::StartAndStopService
        );
        shortcut_register!(
            (app, shortcuts, actions),
            gettext("Awesome E-IMZO") => "<Control>a",
            AwesomeAction => { AwesomeModel::builder().launch(()).detach(); }
        );

        action_register!(actions, ShortcutsAction => {
            ShortcutsDialog::builder()
            .launch(ShortcutsDialogInit(shortcuts.to_owned()))
            .detach();
        });
        action_register!(actions, AboutAction => { AboutDialog::builder().launch(()).detach(); });
        action_register!(actions, LocalhostAction => { Localhost::builder().launch(()).detach(); });

        actions.register_for_widget(&widgets.main_window);
    }
}

relm4::new_action_group!(pub WindowActionGroup, "win");
relm4::new_stateless_action!(AwesomeAction, WindowActionGroup, "awesome");
relm4::new_stateless_action!(pub ShortcutsAction, WindowActionGroup, "show-help-overlay");
relm4::new_stateless_action!(AboutAction, WindowActionGroup, "about");
relm4::new_stateless_action!(LocalhostAction, WindowActionGroup, "localhost");
relm4::new_stateless_action!(
    StartAndStopServiceAction,
    WindowActionGroup,
    "start-and-stop-service"
);
relm4::new_stateless_action!(QuitAction, WindowActionGroup, "quit");
