use engine::run;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().init();
    if let Err(e) = run().await {
        tracing::error!("{e}");
    }
}
