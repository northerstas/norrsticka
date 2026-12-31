use norrsticka_core::{inspect, install, InstallMode, InstallRequest, Progress, ProgressSink, Stage};
use std::env;
use std::path::PathBuf;
use std::process;

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: norrsticka-core inspect IMAGE");
        eprintln!("       norrsticka-core install IMAGE --payload FILE [--fresh]");
        process::exit(2);
    }
    let cmd = args.remove(0);
    let rc = match cmd.as_str() {
        "inspect" => cmd_inspect(&args),
        "install" => cmd_install(&args),
        _ => {
            eprintln!("unknown command {cmd}");
            2
        }
    };
    process::exit(rc);
}

fn cmd_inspect(args: &[String]) -> i32 {
    if args.len() != 1 {
        eprintln!("inspect needs IMAGE");
        return 2;
    }
    match inspect(PathBuf::from(&args[0]).as_path()) {
        Ok(info) => {
            println!("valid={}", info.valid);
            println!("version={:?}", info.version);
            println!("p1_start={} p1_count={}", info.p1_start, info.p1_count);
            println!("p2_start={} p2_count={}", info.p2_start, info.p2_count);
            println!("reserved_after_p2={}", info.reserved_bytes_after_p2);
            println!("label={:?}", info.label);
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn cmd_install(args: &[String]) -> i32 {
    let mut image = None;
    let mut payload = None;
    let mut fresh = false;
    let mut gpt = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--payload" => {
                i += 1;
                payload = args.get(i).cloned();
            }
            "--fresh" => fresh = true,
            "--gpt" => gpt = true,
            other if image.is_none() => image = Some(other.to_string()),
            other => {
                eprintln!("unexpected {other}");
                return 2;
            }
        }
        i += 1;
    }
    let Some(image) = image else {
        eprintln!("install needs IMAGE");
        return 2;
    };
    let Some(payload) = payload else {
        eprintln!("install needs --payload");
        return 2;
    };
    struct Print {
        last: Stage,
        started: std::time::Instant,
        stage_at: std::time::Instant,
    }
    impl ProgressSink for Print {
        fn on_progress(&mut self, progress: Progress) {
            if progress.stage != self.last {
                eprintln!(
                    "timing {:?} {} ms",
                    self.last,
                    self.stage_at.elapsed().as_millis()
                );
                self.last = progress.stage;
                self.stage_at = std::time::Instant::now();
            }
            eprintln!("progress {} {:?}", progress.percent, progress.stage);
        }
    }
    let image_path = PathBuf::from(image);
    let payload_path = PathBuf::from(payload);
    let req = InstallRequest {
        image: image_path.as_path(),
        payload_xz: payload_path.as_path(),
        allow_virtual: false,
        mode: if fresh {
            InstallMode::Fresh
        } else {
            InstallMode::Auto
        },
        expected_size: None,
        expected_model: None,
        expected_serial: None,
        gpt,
    };
    let mut print = Print {
        last: Stage::Inspect,
        started: std::time::Instant::now(),
        stage_at: std::time::Instant::now(),
    };
    match install(req, &mut print) {
        Ok(r) => {
            eprintln!(
                "timing {:?} {} ms",
                print.last,
                print.stage_at.elapsed().as_millis()
            );
            eprintln!("timing total {} ms", print.started.elapsed().as_millis());
            println!(
                "ok updated={} p2_start={} cluster={}",
                r.updated, r.layout.p2_start, r.layout.cluster_bytes
            );
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
