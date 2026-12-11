#![forbid(unsafe_code)]
#[tokio::main]
async fn main() -> std::io::Result<()> {
    eprintln!("LRE local research service: http://127.0.0.1:8765 (synthetic data only)");
    lre_http::run().await
}
