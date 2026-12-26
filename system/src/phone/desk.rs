//! The way from this process to the user: news for the page go through the bridge, and messages of
//! the system through D-Bus, where they can have buttons.

use super::bus::{Arg, Bus};
use super::hub::{Desk, Hub, Notice};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock, Weak};

const NOTICES: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

pub struct Post {
    door: Mutex<std::io::Stdout>,
    bus: Option<Arc<Bus>>,
    /// The number of a message for each of its keys.
    shown: Mutex<HashMap<String, u32>>,
}

impl Post {
    pub fn new(bus: Option<Arc<Bus>>) -> Arc<Post> {
        Arc::new(Post { door: Mutex::new(std::io::stdout()), bus, shown: Mutex::default() })
    }

    /// One line for the bridge.
    pub fn say(&self, message: &Value) {
        let mut door = self.door.lock().unwrap();
        let _ = door.write_all(format!("{message}\n").as_bytes()).and_then(|()| door.flush());
    }

    /// Passes the clicks on messages on.
    pub fn follow(self: &Arc<Self>, hub: &Arc<Hub>) {
        static HUB: OnceLock<Weak<Hub>> = OnceLock::new();
        let _ = HUB.set(Arc::downgrade(hub));
        let Some(bus) = &self.bus else { return };
        let post = Arc::clone(self);
        let rule = format!("type='signal',interface='{NOTICES}',path='{PATH}'");
        let result = bus.listen(&[&rule], move |message| {
            if message.interface != NOTICES {
                return;
            }
            let Some(number) = message.body.first().and_then(Value::as_u64) else { return };
            let key = post.shown.lock().unwrap().iter().find(|(_, shown)| u64::from(**shown) == number).map(|(key, _)| key.clone());
            let Some(key) = key else { return };
            match message.member.as_str() {
                "ActionInvoked" => {
                    if let Some(hub) = HUB.get().and_then(Weak::upgrade) {
                        hub.pressed(&key, message.text(1));
                    }
                }
                "NotificationClosed" => drop(post.shown.lock().unwrap().remove(&key)),
                _ => {}
            }
        });
        if let Err(reason) = result {
            eprintln!("Clicks on messages are not noticed: {reason}");
        }
    }
}

/// Some programs read the text of a message as if it were a page.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

impl Desk for Post {
    fn event(&self, value: Value) {
        self.say(&json!({ "event": value }));
    }

    fn tell(&self, notice: Notice) {
        let Some(bus) = &self.bus else { return };
        let old = self.shown.lock().unwrap().get(&notice.key).copied().unwrap_or(0);
        // A click on the message itself does what "open" does, and always leads to the app.
        let label = notice.actions.iter().find(|(action, _)| action == "open").map_or("Show", |(_, label)| label);
        let mut actions = vec!["default".to_owned(), label.to_owned()];
        for (action, label) in notice.actions.iter().filter(|(action, _)| action != "open") {
            actions.extend([action.clone(), label.clone()]);
        }
        let mut hints = vec![("urgency", Arg::Byte(if notice.urgent { 2 } else { 1 }))];
        // The page shows it as one of Messages then, also when that app is locked.
        if notice.is_text {
            hints.push(("desktop-entry", "universal-os-messages".into()));
        }
        let args = [
            (if notice.is_text { "Messages" } else { "Phone" }).into(), Arg::U32(old), "".into(), notice.title.as_str().into(), Arg::Text(escape(&notice.text)), Arg::Texts(actions), Arg::Map(hints),
            Arg::I32(if notice.urgent { 0 } else { -1 }),
        ];
        match bus.call(NOTICES, PATH, NOTICES, "Notify", &args, 10) {
            Ok(answer) => {
                if let Some(number) = answer.first().and_then(Value::as_u64) {
                    self.shown.lock().unwrap().insert(notice.key, number as u32);
                }
            }
            Err(reason) => eprintln!("A message was not shown: {reason}"),
        }
    }

    fn untell(&self, key: &str) {
        let Some(number) = self.shown.lock().unwrap().remove(key) else { return };
        if let Some(bus) = &self.bus {
            let _ = bus.call(NOTICES, PATH, NOTICES, "CloseNotification", &[Arg::U32(number)], 5);
        }
    }
}
