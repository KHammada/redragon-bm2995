mod device;
mod proto;
mod state;

use adw::prelude::*;
use gtk::{gdk, glib};
use gtk4 as gtk;
use libadwaita as adw;
use proto::{BUTTONS, Cmd, LIGHT_MODES, Light, Rgb};
use std::{cell::RefCell, io, rc::Rc, time::Duration};

const APP_ID: &str = "io.github.khammada.RedragonBm2995";

type Choices = Vec<(String, u8)>;

fn main() -> glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(build);
    app.run()
}

fn named(items: &[(&str, u8)]) -> Choices {
    items.iter().map(|&(n, u)| (n.to_string(), u)).collect()
}

/// Button action kinds, in UI order. Values are what the vendor app writes into the `F6` frame.
fn action_lists() -> [Choices; 4] {
    // Ids follow the vendor list order (Left, Right, Middle, Forward, Backward, DPI cycle).
    let mouse = named(&[
        ("Left button", 208),
        ("Right button", 209),
        ("Middle button", 210),
        ("Forward", 211),
        ("Backward", 212),
        ("DPI cycle", 213),
    ]);

    let mut keys: Choices = (b'A'..=b'Z')
        .enumerate()
        .map(|(i, c)| ((c as char).to_string(), 4 + i as u8))
        .collect();
    keys.extend(
        ('1'..='9')
            .enumerate()
            .map(|(i, c)| (c.to_string(), 30 + i as u8)),
    );
    keys.push(("0".into(), 39));
    keys.extend((1..=12u8).map(|n| (format!("F{n}"), 57 + n)));
    keys.extend(named(&[
        ("Enter", 40),
        ("Escape", 41),
        ("Backspace", 42),
        ("Tab", 43),
        ("Space", 44),
        ("Right", 79),
        ("Left", 80),
        ("Down", 81),
        ("Up", 82),
    ]));
    let shortcut = keys.clone();
    keys.extend(named(&[
        ("Left Ctrl", 0xE0),
        ("Left Shift", 0xE1),
        ("Left Alt", 0xE2),
        ("Left Super", 0xE3),
    ]));

    // Captured from the vendor app. Web entries F3..F8 follow list order and were not seen on the wire.
    let media = named(&[
        ("Play / Pause", 0xEE),
        ("Stop", 0xEC),
        ("Previous track", 0xED),
        ("Next track", 0xEF),
        ("Volume up", 0xEA),
        ("Volume down", 0xE9),
        ("Mute", 0xEB),
        ("Media player", 0xE8),
        ("Email", 0xF0),
        ("Browser home", 0xF1),
        ("Calculator", 0xF2),
        ("My Computer", 0xF9),
        ("Browser back", 0xF3),
        ("Browser forward", 0xF4),
        ("Browser stop", 0xF5),
        ("Browser refresh", 0xF6),
        ("Browser search", 0xF7),
        ("Browser favorites", 0xF8),
    ]);
    [mouse, keys, shortcut, media]
}

fn combo(title: &str, items: &[&str], selected: u32) -> adw::ComboRow {
    adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(items))
        .selected(selected)
        .build()
}

fn spin(title: &str, subtitle: &str, min: f64, max: f64, step: f64, value: f64) -> adw::SpinRow {
    let r = adw::SpinRow::with_range(min, max, step);
    r.set_title(title);
    r.set_subtitle(subtitle);
    r.set_value(value);
    r
}

/// Runs `f` once, 200 ms after the last call. Spin rows and color pickers fire many events per drag.
fn debounce(f: impl Fn() + 'static) -> Rc<dyn Fn()> {
    let f = Rc::new(f);
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    Rc::new(move || {
        if let Some(id) = pending.borrow_mut().take() {
            id.remove();
        }
        let (f, p) = (f.clone(), pending.clone());
        let id = glib::timeout_add_local_once(Duration::from_millis(200), move || {
            p.borrow_mut().take();
            f();
        });
        *pending.borrow_mut() = Some(id);
    })
}

fn group(title: &str, description: &str, rows: &[&gtk::Widget]) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder()
        .title(title)
        .description(description)
        .build();
    for r in rows {
        g.add(*r);
    }
    g
}

fn page(title: &str, groups: &[&adw::PreferencesGroup]) -> adw::PreferencesPage {
    let p = adw::PreferencesPage::builder().title(title).build();
    for g in groups {
        p.add(*g);
    }
    p
}

fn report(toasts: &adw::ToastOverlay, r: io::Result<()>) {
    let Err(e) = r else { return };
    let msg = if e.kind() == io::ErrorKind::PermissionDenied {
        "No permission for /dev/hidraw*. Install udev/70-redragon-bm2995.rules and replug."
            .to_string()
    } else {
        format!("Failed: {e}")
    };
    toasts.add_toast(adw::Toast::new(&msg));
}

fn buttons_page(toasts: &adw::ToastOverlay) -> adw::PreferencesPage {
    let lists = Rc::new(action_lists());
    let profile = combo("Profile", &["1", "2", "3"], 0);
    let button = combo("Button", &BUTTONS.map(|b| b.0), 3);
    let kind = combo(
        "Action type",
        &[
            "Mouse function",
            "Keyboard key",
            "Shortcut",
            "Media and browser",
        ],
        0,
    );
    let names = |l: &Choices| l.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    let first = names(&lists[0]);
    let action = combo(
        "Action",
        &first.iter().map(String::as_str).collect::<Vec<_>>(),
        0,
    );
    action.set_expression(Some(gtk::PropertyExpression::new(
        gtk::StringObject::static_type(),
        None::<gtk::Expression>,
        "string",
    )));
    action.set_enable_search(true);

    let switches: Rc<Vec<adw::SwitchRow>> = Rc::new(
        ["Ctrl", "Shift", "Alt", "Super"]
            .iter()
            .map(|n| adw::SwitchRow::builder().title(*n).build())
            .collect(),
    );
    let mods = group(
        "Modifiers",
        "Held while the key is pressed.",
        &switches.iter().map(|s| s.upcast_ref()).collect::<Vec<_>>(),
    );
    mods.set_visible(false);

    let send = {
        let (t, p, b, k, a, sw, lists) = (
            toasts.clone(),
            profile.clone(),
            button.clone(),
            kind.clone(),
            action.clone(),
            switches.clone(),
            lists.clone(),
        );
        debounce(move || {
            let (profile, button) = (p.selected() as u8 + 1, BUTTONS[b.selected() as usize].1);
            let kind = k.selected() as usize;
            let Some(&(_, usage)) = lists[kind].get(a.selected() as usize) else {
                return;
            };
            let mods = sw
                .iter()
                .enumerate()
                .fold(0u8, |m, (i, s)| m | (s.is_active() as u8) << i);
            let r = if kind == 2 && mods != 0 {
                device::send_combo(profile, button, mods, usage)
            } else {
                device::send(Cmd::KeyAssign {
                    profile,
                    button,
                    usage,
                })
            };
            report(&t, r);
        })
    };
    {
        let (lists, action, mods, send) =
            (lists.clone(), action.clone(), mods.clone(), send.clone());
        kind.connect_selected_notify(move |k| {
            let i = k.selected() as usize;
            let n = names(&lists[i]);
            action.set_model(Some(&gtk::StringList::new(
                &n.iter().map(String::as_str).collect::<Vec<_>>(),
            )));
            action.set_selected(0);
            action.set_title(["Function", "Key", "Key", "Function"][i]);
            mods.set_visible(i == 2);
            send();
        });
    }
    {
        let send = send.clone();
        action.connect_selected_notify(move |_| send());
    }
    for sw in switches.iter() {
        let send = send.clone();
        sw.connect_active_notify(move |_| send());
    }

    let target = group(
        "Target",
        "Button and profile to change. The mouse cannot report its settings: lighting, DPI, polling rate and profile show what this app last sent. Button assignments are not remembered.",
        &[profile.upcast_ref(), button.upcast_ref()],
    );
    let what = group(
        "Action",
        "Saved in the mouse as soon as you change it. Factory reset (Device page) undoes it.",
        &[kind.upcast_ref(), action.upcast_ref()],
    );
    page("Buttons", &[&target, &what, &mods])
}

fn lighting_page(toasts: &adw::ToastOverlay) -> adw::PreferencesPage {
    let mode = combo("Effect", &LIGHT_MODES, 4);
    let brightness = spin("Brightness", "0 to 5", 0.0, 5.0, 1.0, 5.0);
    let speed = spin("Speed", "0 to 2", 0.0, 2.0, 1.0, 2.0);
    let color = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::new()));
    color.set_rgba(&gdk::RGBA::new(1.0, 0.0, 0.0, 1.0));
    color.set_valign(gtk::Align::Center);
    mode.set_selected(state::get("light.mode").unwrap_or(4));
    brightness.set_value(state::get("light.brightness").unwrap_or(5.0));
    speed.set_value(state::get("light.speed").unwrap_or(2.0));
    if let Some(c) =
        state::get::<String>("light.color").and_then(|h| gdk::RGBA::parse(format!("#{h}")).ok())
    {
        color.set_rgba(&c);
    }
    let color_row = adw::ActionRow::builder()
        .title("Color")
        .subtitle("Used by Steady and Breathing")
        .build();
    color_row.add_suffix(&color);

    let send = {
        let (t, m, b, s, c) = (
            toasts.clone(),
            mode.clone(),
            brightness.clone(),
            speed.clone(),
            color.clone(),
        );
        debounce(move || {
            let rgba = c.rgba();
            let q = |f: f32| (f.clamp(0.0, 1.0) * 255.0).round() as u8;
            state::set("light.mode", m.selected());
            state::set("light.brightness", b.value());
            state::set("light.speed", s.value());
            state::set(
                "light.color",
                format!(
                    "{:02x}{:02x}{:02x}",
                    q(rgba.red()),
                    q(rgba.green()),
                    q(rgba.blue())
                ),
            );
            let cmd = Cmd::Light(Light {
                mode: m.selected() as u8,
                brightness: b.value() as u8,
                speed: s.value() as u8,
                colorful: false,
                direction: 0,
                color: Rgb(q(rgba.red()), q(rgba.green()), q(rgba.blue())),
            });
            report(&t, device::send(cmd));
        })
    };
    {
        let s = send.clone();
        mode.connect_selected_notify(move |_| s());
        let s = send.clone();
        brightness.connect_value_notify(move |_| s());
        let s = send.clone();
        speed.connect_value_notify(move |_| s());
        let s = send.clone();
        color.connect_rgba_notify(move |_| s());
    }
    let g = group(
        "Side light",
        "Applied as you change it.",
        &[
            mode.upcast_ref(),
            color_row.upcast_ref(),
            brightness.upcast_ref(),
            speed.upcast_ref(),
        ],
    );
    page("Lighting", &[&g])
}

fn performance_page(toasts: &adw::ToastOverlay) -> adw::PreferencesPage {
    let slot = combo("Stage", &["1", "2", "3", "4", "5"], 0);
    let dpi = spin(
        "DPI",
        "100 to 3200, in steps of 100",
        100.0,
        3200.0,
        100.0,
        800.0,
    );
    let colors: Vec<String> = (1..=8).map(|n| format!("Color {n}")).collect();
    let dpi_color = combo(
        "Wheel light color",
        &colors.iter().map(String::as_str).collect::<Vec<_>>(),
        0,
    );
    slot.set_selected(state::get("dpi.slot").unwrap_or(0));
    dpi.set_value(state::get("dpi.value").unwrap_or(800.0));
    dpi_color.set_selected(state::get("dpi.color").unwrap_or(0));
    dpi_color.set_subtitle("Which color is which is not mapped yet");
    let send = {
        let (t, s, d, c) = (toasts.clone(), slot.clone(), dpi.clone(), dpi_color.clone());
        debounce(move || {
            state::set("dpi.slot", s.selected());
            state::set("dpi.value", d.value());
            state::set("dpi.color", c.selected());
            let cmd = Cmd::Dpi {
                slot: s.selected() as u8,
                color: c.selected() as u8,
                dpi_step: (d.value() as u32 / 100 - 1) as u8,
            };
            report(&t, device::send(cmd));
        })
    };
    {
        let s = send.clone();
        dpi.connect_value_notify(move |_| s());
        dpi_color.connect_selected_notify(move |_| send());
    }
    slot.set_subtitle("Pick the stage to edit. Changing DPI or color writes to it.");
    let g_dpi = group(
        "DPI stage",
        "The wheel light shows the color of the active stage.",
        &[slot.upcast_ref(), dpi.upcast_ref(), dpi_color.upcast_ref()],
    );

    let rate = combo(
        "Polling rate",
        &["125 Hz", "250 Hz", "500 Hz", "1000 Hz"],
        3,
    );
    rate.set_selected(state::get("rate").unwrap_or(3));
    {
        let t = toasts.clone();
        rate.connect_selected_notify(move |r| {
            state::set("rate", r.selected());
            report(&t, device::send(Cmd::ReportRate(r.selected() as u8)))
        });
    }
    let g_rate = group(
        "Report rate",
        "Higher is more responsive and uses more battery.",
        &[rate.upcast_ref()],
    );
    page("Performance", &[&g_dpi, &g_rate])
}

fn device_page(toasts: &adw::ToastOverlay, win: &adw::ApplicationWindow) -> adw::PreferencesPage {
    let profile = combo("Active profile", &["1", "2", "3"], 0);
    profile.set_selected(state::get("profile").unwrap_or(0));
    {
        let t = toasts.clone();
        profile.connect_selected_notify(move |p| {
            state::set("profile", p.selected());
            report(&t, device::send(Cmd::Profile(p.selected() as u8 + 1)))
        });
    }
    let g_profile = group(
        "Profile",
        "The mouse keeps three profiles. Switching takes effect immediately.",
        &[profile.upcast_ref()],
    );

    let reset = gtk::Button::builder()
        .label("Factory reset")
        .valign(gtk::Align::Center)
        .css_classes(["destructive-action"])
        .build();
    let row = adw::ActionRow::builder()
        .title("Restore factory settings")
        .subtitle("Erases all profiles, DPI stages, buttons and lighting.")
        .build();
    row.add_suffix(&reset);
    let g_reset = group("Reset", "", &[row.upcast_ref()]);

    let (t, w) = (toasts.clone(), win.clone());
    reset.connect_clicked(move |_| {
        let d = adw::AlertDialog::new(
            Some("Factory reset?"),
            Some("All settings stored in the mouse will be erased."),
        );
        d.add_responses(&[("cancel", "Cancel"), ("reset", "Reset")]);
        d.set_response_appearance("reset", adw::ResponseAppearance::Destructive);
        d.set_default_response(Some("cancel"));
        d.set_close_response("cancel");
        let t = t.clone();
        d.connect_response(None, move |_, id| {
            if id != "reset" {
                return;
            }
            let r = device::send(Cmd::FactoryReset);
            let failed = r.is_err();
            report(&t, r);
            if !failed {
                // Same values the reset handler sends below; the rest are unconfirmed app defaults.
                state::clear();
                state::set("light.mode", 0);
                state::set("light.brightness", 5);
                state::set("light.speed", 2);
                state::set("light.color", "000000");
                t.add_toast(adw::Toast::new(
                    "Factory reset sent. Restart the app so the controls match the mouse.",
                ));
                // The vendor app restores default lighting 1.5 s after the reset.
                glib::timeout_add_local_once(Duration::from_millis(1500), || {
                    let _ = device::send(Cmd::Light(Light {
                        mode: 0,
                        brightness: 5,
                        speed: 2,
                        colorful: false,
                        direction: 0,
                        color: Rgb(0, 0, 0),
                    }));
                });
            }
        });
        d.present(Some(&w));
    });
    page("Device", &[&g_profile, &g_reset])
}

fn sidebar_row(icon: &str, label: &str) -> gtk::ListBoxRow {
    let b = gtk::Box::builder()
        .spacing(12)
        .margin_top(10)
        .margin_bottom(10)
        .margin_start(6)
        .margin_end(6)
        .build();
    b.append(&gtk::Image::from_icon_name(icon));
    b.append(&gtk::Label::builder().label(label).xalign(0.0).build());
    gtk::ListBoxRow::builder().child(&b).build()
}

fn build(app: &adw::Application) {
    let toasts = adw::ToastOverlay::new();
    let win = adw::ApplicationWindow::builder()
        .application(app)
        .title("Redragon BM-2995")
        .default_width(860)
        .default_height(640)
        .width_request(360)
        .build();

    let sections: [(&str, &str, adw::PreferencesPage); 4] = [
        ("Buttons", "input-mouse-symbolic", buttons_page(&toasts)),
        (
            "Lighting",
            "keyboard-brightness-symbolic",
            lighting_page(&toasts),
        ),
        (
            "Performance",
            "applications-system-symbolic",
            performance_page(&toasts),
        ),
        (
            "Device",
            "preferences-system-symbolic",
            device_page(&toasts, &win),
        ),
    ];

    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .build();
    let list = gtk::ListBox::builder()
        .css_classes(["navigation-sidebar"])
        .build();
    for (name, icon, p) in &sections {
        stack.add_named(p, Some(name));
        list.append(&sidebar_row(icon, name));
    }

    let side_bar = adw::ToolbarView::new();
    side_bar.add_top_bar(&adw::HeaderBar::new());
    side_bar.set_content(Some(
        &gtk::ScrolledWindow::builder()
            .child(&list)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build(),
    ));
    let sidebar_page = adw::NavigationPage::builder()
        .title("BM-2995")
        .child(&side_bar)
        .build();

    let content = adw::ToolbarView::new();
    content.add_top_bar(&adw::HeaderBar::new());
    content.set_content(Some(&stack));
    let content_page = adw::NavigationPage::builder()
        .title("Buttons")
        .child(&content)
        .build();

    let split = adw::NavigationSplitView::builder()
        .sidebar(&sidebar_page)
        .content(&content_page)
        .min_sidebar_width(200.0)
        .max_sidebar_width(260.0)
        .build();

    let titles: Vec<&'static str> = sections.iter().map(|s| s.0).collect();
    {
        let (stack, content_page) = (stack.clone(), content_page.clone());
        list.connect_row_selected(move |_, row| {
            if let Some(r) = row {
                let t = titles[r.index() as usize];
                stack.set_visible_child_name(t);
                content_page.set_title(t);
            }
        });
    }
    {
        let split = split.clone();
        list.connect_row_activated(move |_, _| split.set_show_content(true));
    }
    list.select_row(list.row_at_index(0).as_ref());

    let bp = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        640.0,
        adw::LengthUnit::Sp,
    ));
    bp.add_setter(&split, "collapsed", Some(&true.to_value()));
    win.add_breakpoint(bp);

    let banner = adw::Banner::builder().build();
    let refresh = {
        let banner = banner.clone();
        move || match device::find() {
            None => {
                banner.set_title("BM-2995 not found. Plug in the receiver or wake the mouse.");
                banner.set_revealed(true);
            }
            Some(d) if d.family == proto::Family::Wired => {
                banner.set_title("Cable mode: commands are untested here and may do nothing. Use the 2.4G receiver.");
                banner.set_revealed(true);
            }
            Some(_) => banner.set_revealed(false),
        }
    };
    refresh();
    glib::timeout_add_local(Duration::from_secs(2), move || {
        refresh();
        glib::ControlFlow::Continue
    });

    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.append(&banner);
    split.set_vexpand(true);
    body.append(&split);
    toasts.set_child(Some(&body));
    win.set_content(Some(&toasts));
    win.present();
}
