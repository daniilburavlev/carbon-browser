use render::RenderLoop;

fn main() -> anyhow::Result<()> {
    let mut render_loop = RenderLoop::new()?;
    let (tx, rx) = render_loop.split()?;
    render_loop.run()?;
    Ok(())
}
