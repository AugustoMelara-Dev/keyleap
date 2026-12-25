fn main() {
    packaging::dress(
        "tagleap-settings.exe",
        &format!("{} settings", tagleap_core::name::APP_NAME),
    );
}
