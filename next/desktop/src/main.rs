#![windows_subsystem = "windows"]
use utm_desktop::model;
mod win;
fn main() {
    unsafe { win::run() }
}
