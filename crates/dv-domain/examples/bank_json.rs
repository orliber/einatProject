//! Writes her bank of wording (masculine, no case) as JSON for the browser preview:
//! `cargo run -p dv-domain --example bank_json -- apps/desktop/src/web/phraseBank.json`

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "apps/desktop/src/web/phraseBank.json".into());
    let groups = dv_domain::bank_groups(&dv_domain::BankContext::default());
    let mut json = serde_json::to_string_pretty(&groups)?;
    json.push('\n');
    std::fs::write(path, json)?;
    Ok(())
}
