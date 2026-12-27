pub use slint::ModelRc;

slint::include_modules !();

pub fn run_copier_ui() -> Result<(), slint::PlatformError> {
  let ui = AppWindow::new()?;
  ui.run()
}
