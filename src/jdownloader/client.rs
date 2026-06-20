use anyhow::Result;

// Uses JDownloader's ExternInterface (Cnl2/Flashgot) which listens on port 9666.
// The /flashgot endpoint accepts plain form-encoded URL lists — no encryption needed.
pub fn send_urls(base_url: &str, urls: &[String]) -> Result<()> {
    if urls.is_empty() {
        return Ok(());
    }
    let links = urls.join("\n");

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()?;

    let url = format!("{base_url}/flashgot");
    let resp = client
        .post(&url)
        .form(&[
            ("urls", links.as_str()),
            ("passwords", ""),
            ("source", "Clipboard Parser"),
            ("refer", ""),
        ])
        .send()?;

    if !resp.status().is_success() {
        anyhow::bail!("JDownloader returned HTTP {}", resp.status());
    }
    Ok(())
}
