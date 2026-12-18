//! Runs the MCP server against OBDium's demo vehicle, without the GUI or a car.
//! Handy for trying an agent against the tools.
//!
//!   cargo run --example mcp_demo -- 8765 --allow-writes
//!
//! Args: port (default 8765), then optionally `--allow-writes` to let the
//! agent clear codes and send raw commands, and `--allow-spaces` to let it
//! change Spaces. Those are kept in a temporary folder, not the app's. Run it from the `backend` folder
//! so the recorded demo responses in `./data` are found. Every tool call is
//! printed to stderr.
use std::sync::{atomic::AtomicBool, Arc, Mutex};

use obdium::{
    mcp::{server, spaces::SpaceAccess, ActivityPhase, McpContext},
    space::store::SpaceStore,
    OBD,
};

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let port: u16 = args.iter().find_map(|arg| arg.parse().ok()).unwrap_or(8765);
    let allow_writes = args.iter().any(|arg| arg == "--allow-writes");

    let allow_spaces = args.iter().any(|arg| arg == "--allow-spaces");

    let mut obd = OBD::new();
    obd.connect("DEMO MODE", 0, 0)
        .expect("demo mode does not need an adapter");
    let obd = Arc::new(Mutex::new(obd));

    let context = McpContext::new(
        Arc::new(move || Some(Arc::clone(&obd))),
        Arc::new(|activity| match activity.phase {
            ActivityPhase::Started => {
                eprintln!("-> {} {}", activity.tool, activity.arguments)
            }
            ActivityPhase::Finished => eprintln!(
                "<- {} {} in {} ms",
                activity.tool,
                if activity.ok == Some(true) {
                    "ok"
                } else {
                    "FAILED"
                },
                activity.duration_ms.unwrap_or_default()
            ),
        }),
        Arc::new(AtomicBool::new(allow_writes)),
    )
    .with_explanations(Arc::new(|shown| {
        eprintln!(
            "== explanation for {} from {:?}: {}",
            shown.code, shown.by, shown.explanation.summary
        )
    }))
    .with_spaces(SpaceAccess {
        store: Arc::new(Mutex::new(
            SpaceStore::open(std::env::temp_dir().join("obdium-demo-spaces")).ok(),
        )),
        allow_changes: Arc::new(AtomicBool::new(allow_spaces)),
        editing: Arc::default(),
        maker: Arc::new(Default::default),
        changed: Arc::new(|change| eprintln!("== {:?} {}", change.kind, change.name)),
    });

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let running = server::start(port, context).await?;
            eprintln!("OBDium demo MCP server listening on {}", running.url());
            eprintln!("Press Ctrl+C to stop.");
            std::future::pending::<()>().await;
            Ok(())
        })
}
