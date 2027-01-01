//! Windows shortcuts: tiles that each open one page of Windows Settings (`radios::open_settings`).
//!
//! Nothing runs in Rust; this module exists so they can be switched on or off like the others.

use tauri::AppHandle;

use crate::module::{Module, ModuleId};

pub struct Shortcuts;

impl Shortcuts {
    pub fn new(_app: AppHandle) -> Self {
        Self
    }
}

impl Module for Shortcuts {
    fn id(&self) -> ModuleId {
        ModuleId::Shortcuts
    }

    fn start(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn stop(&mut self) {}
}
