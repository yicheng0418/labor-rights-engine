#![forbid(unsafe_code)]
#[tokio::main]
async fn main()->std::io::Result<()>{
    let token=std::env::var("LRE_GATEWAY_TOKEN")
        .map_err(|_|std::io::Error::new(std::io::ErrorKind::InvalidInput,"LRE_GATEWAY_TOKEN is required"))?;
    lre_gateway::run(&token).await
}
