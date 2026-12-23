fn main() {
    packaging::dress(
        "keyleap-settings.exe",
        &format!("{} settings", keyleap_core::name::APP_NAME),
    );
}
