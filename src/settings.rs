//! ~/.config/<app>/settings.ini, plus the autostart entry.

use crate::Profile;
use gtk::glib;
use std::{cell::RefCell, fs, path::PathBuf};

const GROUP: &str = "Settings";

pub struct Settings {
    file: PathBuf,
    autostart: PathBuf,
    p: &'static Profile,
    keys: RefCell<glib::KeyFile>,
}

impl Settings {
    pub fn load(p: &'static Profile) -> Self {
        let file = glib::user_config_dir().join(p.bin).join("settings.ini");
        let keys = glib::KeyFile::new();
        let _ = keys.load_from_file(&file, glib::KeyFileFlags::NONE);
        let autostart = glib::user_config_dir().join("autostart").join(format!("{}.desktop", p.id));
        Settings { file, autostart, p, keys: RefCell::new(keys) }
    }

    pub fn flag(&self, key: &str) -> bool {
        self.keys.borrow().boolean(GROUP, key).unwrap_or(true)
    }

    pub fn int(&self, key: &str, default: i32) -> i32 {
        self.keys.borrow().integer(GROUP, key).unwrap_or(default)
    }

    pub fn set_flag(&self, key: &str, v: bool) {
        self.keys.borrow().set_boolean(GROUP, key, v);
        self.save();
    }

    pub fn set_ints(&self, values: &[(&str, i32)]) {
        for (k, v) in values {
            self.keys.borrow().set_integer(GROUP, k, *v);
        }
        self.save();
    }

    fn save(&self) {
        let _ = fs::create_dir_all(self.file.parent().unwrap());
        if let Err(e) = self.keys.borrow().save_to_file(&self.file) {
            eprintln!("{}: cannot save settings: {e}", self.p.bin);
        }
    }

    pub fn autostart(&self) -> bool {
        self.autostart.exists()
    }

    pub fn set_autostart(&self, on: bool) {
        let result = if on {
            let exe = std::env::current_exe().unwrap_or_else(|_| self.p.bin.into());
            let _ = fs::create_dir_all(self.autostart.parent().unwrap());
            fs::write(
                &self.autostart,
                format!(
                    "[Desktop Entry]\nType=Application\nName={}\nExec=\"{}\" --hidden\nIcon={}\nX-GNOME-Autostart-Delay=5\n",
                    self.p.name, exe.display(), self.p.id
                ),
            )
        } else {
            fs::remove_file(&self.autostart)
        };
        if let Err(e) = result {
            eprintln!("{}: autostart: {e}", self.p.bin);
        }
    }
}
