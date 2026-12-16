use renderer::run;

fn main() {
    tracing_subscriber::fmt().init();
    if let Err(e) = run() {
        tracing::error!("cannot run app: {e}");
    }
}
